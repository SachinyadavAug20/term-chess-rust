# 05 — Deployment & Distribution

> Status: **Approved runbook** · Tickets: `TICKET-17` … `TICKET-20`
> Audience: whoever is on call when the hosted server is down, and whoever cuts a release.

---

## 1. Deployment Model (and why it is not serverless)

`chessd` is a **stateful, long-lived, bidirectional** service:

| Property | Consequence |
|---|---|
| WebSocket connections live for 5–60 minutes | Cannot run on request/response serverless (Lambda, Cloud Functions) without a WS gateway and an external state store |
| `GameManager` holds live matches, queues, rooms, and clocks **in memory** | Process restarts destroy games; you need one long-running instance with a persistent volume |
| SQLite is a single-writer embedded database | Exactly one writer process; horizontal scale-out requires Postgres + a shared queue (v1.1) |
| Move latency budget is < 50 ms p99 | Always-on container in a nearby region beats any cold-start platform |

Therefore: **one always-on container + one persistent volume + edge TLS**, deployed to Fly.io
(primary) or Railway (alternative). Scale vertically first; shard by region later.

```mermaid
graph LR
    subgraph Users
        U1["termchess TUI<br/>Delhi"]
        U2["termchess TUI<br/>Berlin"]
    end

    subgraph Fly["Fly.io · region bom (Mumbai)"]
        EDGE["Anycast edge<br/>TLS · wss:// · HTTP/2"]
        APP["chessd machine<br/>1 vCPU · 512 MB<br/>min_machines_running=1"]
        VOL[("/data volume<br/>chess.db (WAL)")]
    end

    U1 -- "wss://termchess.fly.dev/ws" --> EDGE
    U2 -- "wss://termchess.fly.dev/ws" --> EDGE
    EDGE -- "ws upgrade (proxied)" --> APP
    APP <--> VOL
    EDGE -- "GET /healthz" --> APP
```

### 1.1 Region choice

`bom` (Mumbai) is the primary because the target audience is India-first and latency to `sin`/`ams`
from Indian ISPs is 40–120 ms vs 5–20 ms to `bom`. Secondary regions are **not** added in v1: a
second machine cannot share the in-memory `GameManager` or the SQLite file. When multi-region is
needed, the path is Postgres + Redis pub/sub + sticky routing (documented as a v1.1 project, not a
config flag).

### 1.2 What must stay true

1. `GET /healthz` returns 200 in < 2 s, always, even under match load.
2. The WS upgrade path is reachable through the platform proxy with `Connection: Upgrade` preserved.
3. The volume is mounted at `/data` and `TERMCHESS_DB=/data/chess.db`.
4. TLS is terminated at the edge; the app trusts `X-Forwarded-Proto` and never terminates TLS itself.
5. Exactly **one** machine runs at a time (see §4.4).

---

## 2. Container Image

### 2.1 Dockerfile (design)

```dockerfile
# syntax=docker/dockerfile:1.7
FROM golang:1.23-bookworm AS build
WORKDIR /src
COPY server/go.mod server/go.sum ./
RUN --mount=type=cache,target=/go/pkg/mod go mod download
COPY server/ ./
COPY protocol/ /protocol/
ARG VERSION=dev
ARG COMMIT=none
RUN --mount=type=cache,target=/go/pkg/mod \
    --mount=type=cache,target=/root/.cache/go-build \
    CGO_ENABLED=0 GOOS=linux go build \
      -trimpath -tags netgo,osusergo \
      -ldflags "-s -w -X main.version=${VERSION} -X main.commit=${COMMIT}" \
      -o /out/chessd ./cmd/chessd

FROM gcr.io/distroless/static-debian12:nonroot
COPY --from=build /out/chessd /chessd
USER nonroot:nonroot
EXPOSE 8080
ENV TERMCHESS_ADDR=0.0.0.0:8080 \
    TERMCHESS_DB=/data/chess.db \
    TERMCHESS_LOG_LEVEL=info
VOLUME ["/data"]
HEALTHCHECK --interval=30s --timeout=3s --start-period=5s CMD ["/chessd", "healthcheck"]
ENTRYPOINT ["/chessd"]
```

Requirements:

- `CGO_ENABLED=0` + `modernc.org/sqlite` → fully static binary, distroless compatible.
- Runs as non-root (`nonroot:nonroot`, uid 65532).
- No shell in the runtime image (distroless) — entrypoint must be a binary, and `HEALTHCHECK` must
  use the binary's own `healthcheck` subcommand (or be omitted in favour of platform checks).
- Image target: < 40 MB compressed.
- `.dockerignore` excludes `client/`, `target/`, `*.db`, `.git/`, `docs/`.

### 2.2 Local verification

```bash
docker build --build-arg VERSION=0.1.0 -t termchess-server:dev .
docker run --rm -p 18080:8080 -v "$PWD/.tmpdata:/data" \
  -e TERMCHESS_ENV=prod -e TERMCHESS_AUTH_SECRET=dev-secret \
  termchess-server:dev
curl -sf localhost:18080/healthz
```

---

## 3. Fly.io Runbook (primary)

### 3.1 One-time setup

```bash
fly auth login
fly launch --no-deploy --name termchess --region bom
fly volumes create chess_data --region bom --size 1 --snapshot-retention 5
fly secrets set TERMCHESS_AUTH_SECRET="$(openssl rand -hex 32)" \
                TERMCHESS_ALLOWED_ORIGIN="https://termchess.fly.dev"
```

`deploy/fly/fly.toml` (checked in; `fly launch` output is replaced by this file):

```toml
app = "termchess"
primary_region = "bom"
kill_signal = "SIGTERM"
kill_timeout = "15s"

[build]
  dockerfile = "Dockerfile"

[env]
  TERMCHESS_ENV = "prod"
  TERMCHESS_ADDR = "0.0.0.0:8080"
  TERMCHESS_DB = "/data/chess.db"
  TERMCHESS_LOG_LEVEL = "info"

[mounts]
  source = "chess_data"
  destination = "/data"

[http_service]
  internal_port = 8080
  force_https = true
  auto_stop_machines = false      # never suspend a live game server
  auto_start_machines = true
  min_machines_running = 1
  processes = ["app"]

  [http_service.concurrency]
    type = "connections"
    hard_limit = 2000
    soft_limit = 1600

[[http_service.checks]]
  grace_period = "5s"
  interval = "15s"
  method = "GET"
  path = "/healthz"
  timeout = "2s"

[[vm]]
  size = "shared-cpu-1x"
  memory = "512mb"
```

### 3.2 Deploy

```bash
fly deploy --config deploy/fly/fly.toml
fly status
fly logs --no-tail
curl -sf https://termchess.fly.dev/healthz
```

Rollout safety:

- `kill_timeout = 15s` gives `chessd` time to emit `server_notice`, abort matches, and flush the DB.
- Fly runs a new machine before stopping the old one — but with **one** machine and a mounted volume,
  the platform stops the old machine first. Accept ~5–15 s of downtime per deploy; announce deploys
  in advance for a rated-ladder environment (not needed pre-1.0).
- `fly deploy --strategy immediate` is acceptable for emergency rollbacks.

### 3.3 Rollback

```bash
fly releases                       # find the previous version
fly deploy --image registry.fly.io/termchess:<previous> --strategy immediate
# or: fly releases rollback <version>
```

Data safety: rollback never touches the volume. If a migration is not backward compatible, ship it
in two steps (expand → migrate → contract) — see §9.4.

### 3.4 Scale & inspect

```bash
fly scale show
fly scale count 1                  # MUST remain 1 (in-memory state + sqlite writer)
fly ssh console -a termchess -C "ls -lh /data"
fly ssh console -a termchess -C "/chessd healthcheck"
```

### 3.5 Common failures

| Symptom | Cause | Fix |
|---|---|---|
| 502 on `/healthz` | app crashed on startup (missing `TERMCHESS_AUTH_SECRET` in prod) | `fly logs`, set secret |
| WS upgrade fails but HTTP works | proxy buffering / `Connection` header stripped | verify `force_https`, use `/ws` path, check client URL scheme `wss://` |
| `database is locked` | two processes writing the same volume | ensure `fly scale count 1`; check for orphaned machines |
| Machine restarts in a loop | OOM at 512 MB with many matches | `fly scale vm shared-cpu-2x --memory 1024` |
| Health check flaps | `/healthz` blocked by long GC or lock | move DB ping off the hot path; see §9.2 |

---

## 4. Railway Runbook (alternative)

```json
// deploy/railway/railway.json
{
  "$schema": "https://railway.app/railway.schema.json",
  "build": { "builder": "DOCKERFILE", "dockerfilePath": "Dockerfile" },
  "deploy": {
    "startCommand": "/chessd",
    "healthcheckPath": "/healthz",
    "healthcheckTimeout": 30,
    "restartPolicyType": "ON_FAILURE",
    "restartPolicyMaxRetries": 10,
    "numReplicas": 1
  }
}
```

Steps:

```bash
railway login
railway init --name termchess
railway add --plugin volume          # mount at /data in the dashboard
railway variables set TERMCHESS_ENV=prod TERMCHESS_DB=/data/chess.db
railway variables set TERMCHESS_AUTH_SECRET="$(openssl rand -hex 32)"
railway up
railway domain                       # → https://termchess-production.up.railway.app
```

Constraints and gotchas:

- **`numReplicas` must stay 1.** Railway can otherwise run two containers against one volume and
  corrupt SQLite. Pin it in `railway.json` and verify after every deploy.
- Railway's proxy supports WebSockets on the public domain; the client must use `wss://`.
- Sleep/idle behaviour must be disabled (paid plan); a slept container drops all matches.
- Volume snapshots are not automatic on every plan — schedule `scripts/backup.sh` (§6.3).

---

## 5. Client Release Engineering (`cargo-dist`)

### 5.1 Why cargo-dist

One declarative config produces: cross-compiled archives, SHA-256 checksums, a shell installer, a
PowerShell installer, a Homebrew formula, and the GitHub Release — all on a `v*` tag. Hand-rolled
matrix workflows drift; cargo-dist is generated, upgradeable, and reproducible.

### 5.2 `dist-workspace.toml`

```toml
[dist]
cargo-dist-version = "0.28.0"
ci = "github"
installers = ["shell", "powershell", "homebrew"]
tap = "termchess/homebrew-tap"
publish-jobs = ["homebrew"]
pr-run-mode = "plan"
# Every build bakes the hosted endpoint.
[dist.env]
TERMCHESS_DEFAULT_SERVER_URL = "wss://termchess.fly.dev/ws"

[dist.github-releases]
prerelease = false

[dist.targets]
# musl = static Linux binaries that run on any distro (incl. Alpine)
x86_64-unknown-linux-musl = true
aarch64-unknown-linux-musl = true
x86_64-apple-darwin = true
aarch64-apple-darwin = true
x86_64-pc-windows-msvc = true
```

> `cargo-dist` emits and owns `.github/workflows/release.yml`; do not hand-edit it. Re-run
> `cargo dist init` when changing targets so the workflow stays consistent.

### 5.3 Release procedure

```bash
# 1. version bump + changelog
cargo set-version 0.1.0            # or edit Cargo.toml
cargo dist plan                    # review the artifact matrix
git commit -am "chore(release): v0.1.0"
git tag v0.1.0
git push origin main --tags        # ← triggers release.yml

# 2. watch the run
gh run watch

# 3. verify published artifacts
gh release view v0.1.0
curl -fsSL https://github.com/termchess/chess/releases/download/v0.1.0/termchess-installer.sh | sh
```

The workflow must:

1. Build all five targets (musl builds inside the `rust-musl-builder`/cross container that
   cargo-dist provisions).
2. Strip + archive with checksums.
3. Produce `termchess-installer.sh`, `termchess-installer.ps1`, and the Homebrew formula.
4. Create the GitHub Release with all artifacts.
5. Open a PR against `termchess/homebrew-tap` bumping `Formula/termchess.rb`.
6. (Optional, gated on `CARGO_REGISTRY_TOKEN`) `cargo publish` for the crate.

### 5.4 The baked URL vs overrides

```bash
termchess                                   # → wss://termchess.fly.dev/ws (baked)
TERMCHESS_SERVER=ws://localhost:8080/ws termchess
termchess --server ws://192.168.1.20:8080/ws
termchess --show-config                     # prints resolved URL + source + version
```

The baked URL is compiled via `build.rs` (`env!("DEFAULT_SERVER_URL")`), so a self-hoster never edits
source: they set `TERMCHESS_SERVER` or pass `--server`. Release builds MUST bake `wss://`; a build
that bakes `ws://` fails the release job's assertion step.

---

## 6. Operations

### 6.1 Health & metrics

| Endpoint | Purpose | Expected |
|---|---|---|
| `GET /healthz` | Liveness + readiness (platform checks) | `200 {"status":"ok","db":"ok","matches":N}` |
| `GET /metrics` | Prometheus counters/gauges | text exposition |
| `GET /version` | Build identity | `{"version":"0.1.0","commit":"abc123"}` |

Alert on: `chess_ws_connections` dropping to 0 unexpectedly, `/healthz` non-200 for 2 min,
`chess_ws_dropped_total` rate > 1/s, container restarts > 2/hour.

### 6.2 Logs

`slog` JSON to stdout (the platform collects it). Every line carries `ts`, `level`, `msg`, and when
relevant `match_id`, `user_id`, `event`, `duration_ms`. **Never log tokens, passwords, or raw chat
bodies** (chat length + match id only).

### 6.3 Backups (SQLite on a volume)

```bash
# consistent backup using sqlite's online backup API
fly ssh console -a termchess -C \
  "sqlite3 /data/chess.db \".backup '/data/backup-$(date +%F).db'\""
fly sftp get /data/backup-$(date +%F).db ./backups/
```

Run nightly via a scheduled machine or a GitHub Actions cron hitting `fly ssh`. Retain 7 daily + 4
weekly. Restore drill (quarterly): copy the backup to a scratch volume, boot a staging app, run
`scripts/smoke.sh`.

### 6.4 Deploy/rollback checklist

- [ ] `make ci` green on the release commit.
- [ ] Migration is backward compatible (or two-phase).
- [ ] Backup taken within the last 24 h.
- [ ] `fly deploy` / `railway up` completes without restarts.
- [ ] `/healthz` 200 and `wss://` two-client match verified (`deploy/smoke/smoke.sh`).
- [ ] No spike in `chess_ws_dropped_total`.
- [ ] Rollback command and previous image tag noted in the release issue.

---

## 7. Distribution Channels

### 7.1 `cargo install`

```bash
cargo install termchess          # compiles from crates.io
cargo install --git https://github.com/termchess/chess termchess   # bleeding edge
```

Requirements: `Cargo.toml` includes `description`, `license`, `repository`, `homepage`,
`keywords`, `categories`, `rust-version`, `readme`; `include`/`exclude` keeps `tests/` out of the
package when large. Publish order: crate first, then tag (so `cargo install termchess@0.1.0`
works the moment the release lands).

### 7.2 Homebrew Tap

```bash
brew tap termchess/tap
brew install termchess
```

Formula (generated by cargo-dist, reviewed by a human) must define per-platform `url` + `sha256`,
`license "MIT"`, and a `test do` block that asserts `termchess --version`. CI opens the tap PR; a
maintainer merges. Do **not** hand-edit the formula in the tap — the next release overwrites it.

### 7.3 Arch Linux AUR (`-bin`)

`packaging/aur/PKGBUILD` (template committed to the main repo, published to the AUR repo):

```bash
pkgname=termchess-bin
pkgver=0.1.0
pkgrel=1
pkgdesc="Terminal-native online chess for developers"
arch=('x86_64' 'aarch64')
url="https://github.com/termchess/chess"
license=('MIT')
provides=('termchess')
conflicts=('termchess')
source_x86_64=("${url}/releases/download/v${pkgver}/termchess-x86_64-unknown-linux-musl.tar.xz")
source_aarch64=("${url}/releases/download/v${pkgver}/termchess-aarch64-unknown-linux-musl.tar.xz")
sha256sums_x86_64=('REPLACE_WITH_RELEASE_SHA256')
sha256sums_aarch64=('REPLACE_WITH_RELEASE_SHA256')

package() {
  install -Dm755 termchess-*/termchess "$pkgdir/usr/bin/termchess"
  install -Dm644 termchess-*/LICENSE "$pkgdir/usr/share/licenses/$pkgname/LICENSE"
}
```

Publish:

```bash
makepkg --printsrcinfo > .SRCINFO
git clone ssh://aur@aur.archlinux.org/termchess-bin.git
cp PKGBUILD .SRCINFO termchess-bin/ && cd termchess-bin
git add . && git commit -m "upgpkg: termchess-bin 0.1.0-1" && git push
```

Verification: `namcap PKGBUILD`, `makepkg -si` in a clean chroot, `yay -S termchess-bin`.

### 7.4 Nix Flake

```nix
{
  description = "termchess — terminal-native online chess";
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  outputs = { self, nixpkgs }: let
    systems = [ "x86_64-linux" "aarch64-linux" "x86_64-darwin" "aarch64-darwin" ];
    forAll = f: nixpkgs.lib.genAttrs systems (s: f nixpkgs.legacyPackages.${s});
  in {
    packages = forAll (pkgs: {
      default = pkgs.rustPlatform.buildRustPackage {
        pname = "termchess";
        version = "0.1.0";
        src = ./.;
        cargoLock.lockFile = ./client/Cargo.lock;
        buildAndTestSubdir = "client";
        meta = { description = "Terminal-native online chess"; mainProgram = "termchess"; };
      };
    });
    devShells = forAll (pkgs: { default = pkgs.mkShell { inputsFrom = [ self.packages.${pkgs.system}.default ]; }; });
  };
}
```

```bash
nix run github:termchess/chess
nix build .#                    # ./result/bin/termchess
nix flake check
```

`nix flake check` runs in CI on Linux; Darwin is verified in the release workflow (nix on macOS
runners is optional since cargo-dist already covers the binary).

### 7.5 Universal installer (`curl | sh`)

```bash
curl -fsSL https://github.com/termchess/chess/releases/latest/download/termchess-installer.sh | sh
```

The script (generated by cargo-dist) must: detect OS/arch, download the matching archive, verify
the published SHA-256, install to `${TERMCHESS_INSTALL_DIR:-$HOME/.local/bin}`, and print the
`PATH` hint. `sh -s -- --help` documents flags without executing an install. Never pipe to `sh`
from a mutable branch — always the immutable release URL.

### 7.6 Windows

`powershell -c "irm https://github.com/termchess/chess/releases/latest/download/termchess-installer.ps1 | iex"`

Windows Terminal + a Nerd Font is required for the Unicode board; `--ascii` is the guaranteed
fallback.

---

## 8. Versioning & Compatibility

- SemVer for the client crate; `vX.Y.Z` tags. Pre-1.0: minor may break CLI flags (documented in
  `CHANGELOG.md`).
- The wire protocol is versioned independently (`v: 1`). Client and server negotiate via the
  `chess.v1` subprotocol; a client that is *older* than the server must keep working (additive
  protocol changes only within `v: 1`).
- The hosted server supports the last **two** minor client releases. Release notes state the
  minimum supported client version.
- Docker images: `ghcr.io/termchess/chess-server:{sha, 0.1.0, latest}`; `latest` never points at a
  pre-release.

---

## 9. Security Operations

### 9.1 Secrets

| Secret | Where | Rotation |
|---|---|---|
| `TERMCHESS_AUTH_SECRET` | Fly/Railway secret store | Every 90 days; old secret accepted for 24 h via `TERMCHESS_AUTH_SECRET_PREVIOUS` |
| `CARGO_REGISTRY_TOKEN` | GitHub Actions secret | On compromise; scoped to `termchess` |
| AUR SSH key | GitHub Actions secret | Yearly |
| Homebrew tap token | GitHub App token | Yearly |

Never bake secrets into the image; verify with `docker history` and `fly secrets list`.

### 9.2 Edge & application hardening

- `force_https = true`; HSTS is set by the platform edge.
- `TERMCHESS_ALLOWED_ORIGIN` is the exact hosted origin in prod (not `*`).
- Per-IP connection cap and 8 KiB frame cap are enforced in-process (see `plans/00` §9).
- Auth endpoints are rate-limited; failed logins are logged without the attempted password.

### 9.3 Dependency & supply chain

- `go mod verify` + `govulncheck ./...` in CI; `cargo audit` + `cargo deny check`.
- Docker base images pinned by digest; Renovate/Dependabot opens weekly PRs.
- Release artifacts are checksummed; the installer verifies them.

### 9.4 Database migrations

Two-phase only: (1) ship an additive migration read by old and new code; (2) ship the code that
writes the new shape; (3) a later release drops the old columns. Never make a destructive migration
the same deploy as the code that depends on it — rollback would corrupt data.

---

## 10. Production Smoke Test

`deploy/smoke/smoke.sh` (also runnable as `make smoke SERVER=wss://…`):

```bash
#!/usr/bin/env bash
set -euo pipefail
SERVER="${1:-https://termchess.fly.dev}"

echo "▸ health"
curl -fsS "$SERVER/healthz" | jq -e '.status == "ok"' >/dev/null

echo "▸ version"
curl -fsS "$SERVER/version" | jq -e '.version' >/dev/null

echo "▸ websocket handshake"
curl -fsS -o /dev/null -w '%{http_code}\n' \
  -H 'Connection: Upgrade' -H 'Upgrade: websocket' \
  -H 'Sec-WebSocket-Version: 13' -H 'Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==' \
  "$SERVER/ws" | grep -q 101

echo "▸ two-client match (headless)"
go run ./server/test/e2e/cmd/smokeclient --server "$SERVER" --pairs 1

echo "✓ smoke ok"
```

The two-client check is mandatory after every deploy: it proves TLS, upgrade, auth, matchmaking,
one legal move, chat, and resignation all work through the real edge.

---

## 11. Cost & Capacity Notes

| Item | v0.1 assumption |
|---|---|
| Fly machine (shared-cpu-1x, 512 MB) | ~$3–5 / month idle |
| 1 GB volume | ~$0.15 / month |
| Egress | 1 KB/move + 6 KB sync; ~1 MB per game — negligible at hundreds of games/day |
| Practical capacity | ~1–2k concurrent sockets, ~300 active matches on 1 vCPU before p99 degrades |
| First scale step | `shared-cpu-2x` + 1 GB RAM (matches are small; CPU is the constraint) |
| Multi-region | requires Postgres + Redis; budget a project, not a toggle |

---

## 12. Traceability

| Requirement | Section | Ticket |
|---|---|---|
| Distroless image | §2 | 17 |
| Fly.io `bom`, volume, health, TLS | §3 | 17 |
| Railway config | §4 | 17 |
| cargo-dist cross-platform + installers | §5 | 18 |
| Bake `DEFAULT_SERVER_URL`, keep overrides | §5.4 | 11, 18 |
| crates.io / Homebrew / AUR / Nix / curl | §7 | 19 |
| SSH gateway + prod smoke | §10, `plans/04` TICKET-20 | 20 |
| Ops, backups, security | §6, §9 | 17, 20 |
