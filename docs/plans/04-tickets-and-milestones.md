# 04 — Engineering & Deployment Tickets (TICKET-01 … TICKET-20)

> Status: **Execution plan** · Audience: implementing agents and engineers
> Design of record: `plans/00` … `plans/03`; deployment runbook: `plans/05`.

---

## 0. How to Use This Document

1. Read `plans/00` → `plans/05` before touching code.
2. Work tickets **in numeric order**; each assumes its dependencies are merged.
3. One ticket = one branch = one commit. No exceptions.
4. A ticket is done only when its **Verification Command** passes locally *and* in CI.
5. Tick the ticket's checkbox and record the commit SHA **in the same commit** (§2.6).

### 0.1 Workspace topology (read this first)

The design docs and the application repo are deliberately **separate folders**:

```
workspace/
├── plans/                     # this document + 00–05 (authoring copy)
└── project/                   # ← git repository root: README.md, all source, CI, deploy/
```

- **Never** commit application code into `plans/`, and never treat `plans/` as a build root.
- `project/` is the only git repository; all commits, branches, tags, and releases happen there.
- `project/docs/plans/` holds a read-only mirror of `plans/`, refreshed at each milestone
  (`make plans-sync`), so the design ships with the code without mixing authoring churn into it.
- Paths in tickets are shown from the workspace root: `project/…` is a file in the repository,
  `plans/…` is a design document, and a bare `server/…` or `client/…` inside a code block means
  `project/server/…` or `project/client/…`.

---

## 1. Milestones at a Glance

| Milestone | Theme | Tickets | Exit criteria |
|---|---|---|---|
| **M1** | Foundations: monorepo, protocol, server bootstrap | 01–03 | `make build` → `bin/chessd`; protocol fixtures round-trip in Go and Rust; `/healthz` 200 |
| **M2** | Chess engine correctness | 04–06 | Perft depth 4 matches; Scholar's Mate green; `go test -race ./internal/chess` |
| **M3** | Server: match domain, persistence, orchestration, WS | 07–10 | Two `websocat` sessions queue, match, play, chat, and resign |
| **M4** | Rust TUI | 11–14 | Two terminals complete a game; baked URL works with no flags; `--server` overrides |
| **M5** | Integration & hardening | 15–16 | E2E suite green in CI; load benchmark recorded; UX polish merged |
| **M6** | Deployment & distribution | 17–20 | Image on Fly `bom` serving `wss://`; tag publishes 5 binaries + installers; `brew`/`yay`/`nix run` work |
| **M7** | Champion Bots & Legend Personas | 21–25 | Pure Go search engine; 6 Champion personalities with ELO-adaptive strength; BotColleague + empty-queue fallback + `create_bot_match`; TUI `Play vs Legend` + `[BOT]` badge + thinking indicator; `make e2e` bot games green with `-race` + `goleak` |

```mermaid
graph LR
    T01[01 scaffold] --> T02[02 protocol]
    T02 --> T03[03 server bootstrap]
    T02 --> T04[04 board]
    T04 --> T05[05 movegen]
    T05 --> T06[06 rules+san]
    T06 --> T07[07 match domain]
    T07 --> T08[08 store]
    T03 --> T09[09 manager+matchmaking]
    T08 --> T09
    T09 --> T10[10 mediator+ws]
    T10 --> T11[11 tui shell+lobby]
    T11 --> T12[12 board+input]
    T12 --> T13[13 chat+commands]
    T13 --> T14[14 cli+themes+tests]
    T14 --> T15[15 e2e]
    T15 --> T16[16 hardening]
    T16 --> T17[17 docker+fly+railway]
    T17 --> T18[18 cargo-dist]
    T18 --> T19[19 package managers]
    T19 --> T20[20 ssh gateway+smoke]
    T20 --> T21[21 bot search engine]
    T21 --> T22[22 legend personalities]
    T22 --> T23[23 BotColleague + fallback]
    T23 --> T24[24 protocol + TUI]
    T24 --> T25[25 e2e bot integration]
```

---

## 2. Mandatory Git & Execution Rules

These are **blocking requirements**. A commit that violates any of them is rejected even if the code
works.

### 2.1 Atomic commits per ticket

- Every completed ticket ends with **exactly one commit** containing only that ticket's work.
- Never bundle two tickets into one commit. Never split one ticket across commits (none require it).
- Never commit commented-out code, unexplained `TODO`s, `.db` files, build output, or secrets.

### 2.2 Tests must pass before every commit

```bash
# server tickets
cd project/server && gofmt -l . && go vet ./... && go test -race ./...

# client tickets
cd project/client && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test

# protocol / cross-cutting
cd project && make test
```

Red suites block the commit. `git commit --no-verify` is forbidden; fix the hook instead.

### 2.3 Conventional Commits

| Area | Types / scopes |
|---|---|
| Scaffolding, tooling | `chore(repo)`, `chore(hardening)`, `ci(...)` |
| Go engine | `feat(engine)`, `fix(engine)`, `test(engine)` |
| Go server | `feat(server)`, `perf(server)`, `fix(server)` |
| Protocol | `feat(protocol)`, `docs(protocol)` |
| Rust TUI | `feat(tui)`, `fix(tui)` |
| Deployment | `deploy`, `ci(release)`, `chore(dist)` |
| Docs | `docs`, `docs(plans)`, `docs(readme)` |

Subject: imperative, ≤ 72 chars, no trailing period. Body explains **why**. Every commit ends with:

```
Ticket: TICKET-NN
```

Release commits append `Release: vX.Y.Z` instead of a ticket (see §2.8).

### 2.4 Branching & merge policy

```
main                          ← protected
ticket/07-match-lifecycle     ← one branch per ticket, from main
release/v0.1.0                ← optional, only for release hardening
```

- Branch name: `ticket/<NN>-<kebab-slug>`.
- Exactly one commit on the branch relative to `main`.
- PR title = commit subject; PR body = the ticket's acceptance checklist.
- Merge with **rebase** (never squash — squashing rewrites the mandated commit).
- Rebase on `main` and re-run the verification command immediately before merging.

### 2.5 Keep files modular

| Area | Rule |
|---|---|
| Go engine | `board.go`, `move.go`, `movegen.go`, `rules.go`, `san.go`, `fen.go`, `piece_factory.go`, `zobrist.go` — one concern each; no file > 600 lines; no package-level mutable state. |
| Go server | `manager.go` (orchestration), `match.go` (lifecycle), `mediator.go` (chat interfaces + impl), `matchmaking.go` (strategy interface), `score_based.go`/`friend_code.go` (policies), `session.go` (transport only). |
| Rust | `ui/board.rs`, `ui/lobby.rs`, `ui/chat.rs`, `ui/history.rs`, `net/ws.rs`, `update.rs`, `model.rs`, `config.rs`. `update.rs` performs no IO; `ui/*` never mutates `Model`. |
| Deploy | `Dockerfile`, `deploy/fly/fly.toml`, `deploy/railway/railway.json`, `deploy/smoke/smoke.sh` — no environment-specific secrets, only placeholders and documentation. |

If a function exceeds ~60 lines, split it. If a file imports more than 8 project packages, the
module boundary is wrong.

### 2.6 Plan bookkeeping

On completion, in the same commit:

- flip `- [ ] Status: TODO` → `- [x] Status: DONE`;
- replace `**Commit:** TBD` with the short SHA;
- add the milestone to `CHANGELOG.md` under the current unreleased heading.

### 2.7 Commit the plans first

The canonical plans live **outside** the project repo (`../plans/`). Before any implementation
ticket, vendor a snapshot and commit it as the repository's first commit:

```bash
cd project
mkdir -p docs/plans
cp ../plans/00-*.md ../plans/01-*.md ../plans/02-*.md ../plans/03-*.md \
   ../plans/04-*.md ../plans/05-*.md docs/plans/
git add README.md docs/plans
git commit -m "docs(plans): add architecture, implementation tickets, deployment plan, and README"
```

`make plans-sync` re-runs the copy and commits with
`docs(plans): sync design docs at <milestone>` at each milestone boundary. The authoring copy is
never built, published, or installed.

### 2.8 Release & deployment rules

- Tags are immutable: never move or delete a `v*` tag; cut a new patch release instead.
- Never commit secrets. `TERMCHESS_AUTH_SECRET` lives only in the platform secret store.
- A deploy commit must reference the image digest and the smoke-test result in its body.
- `deploy:` commits must not include generated lockfiles from other tickets; keep them scoped.
- Production deploys require a green `make ci` plus `deploy/smoke/smoke.sh` against staging.

---

## 3. Global Definition of Done

- [ ] Acceptance criteria met and demonstrated.
- [ ] `gofmt`/`cargo fmt` clean; `go vet`/`clippy -D warnings` clean.
- [ ] New logic has tests; coverage ≥ 80% for new packages.
- [ ] New dependency justified in the PR body.
- [ ] Public APIs documented (`//`, `///`).
- [ ] No `panic`/`unwrap`/`expect` on user-controlled input paths.
- [ ] No secrets, DB files, `target/`, `bin/`, or release archives committed.
- [ ] `plans/04` checkbox + SHA updated; `CHANGELOG.md` touched.
- [ ] Commit message matches the ticket exactly (subject + trailer).

---

## 4. Tickets

Legend: **Deps** = blocking tickets · **Effort** = ideal days · **Type** = commit scope.

---

### TICKET-01 — Monorepo Scaffold, Go Module, Rust Cargo Workspace, CI

- [ ] Status: `TODO` · **Commit:** `TBD`

| Field | Value |
|---|---|
| Milestone | M1 |
| Deps | none |
| Effort | 1.0 |
| Type | `chore(repo)` |

**Scope / Files**

```
project/.gitignore  .editorconfig  .gitattributes  LICENSE (MIT)
project/Makefile  .golangci.yml  rust-toolchain.toml
project/.github/workflows/ci.yml
project/protocol/README.md                (stub, filled by TICKET-02)
project/server/go.mod                     module github.com/termchess/chess/server · go 1.23
project/server/cmd/chessd/main.go         prints version, exits 0
project/server/internal/config/config.go  env parsing skeleton
project/client/Cargo.toml                 [package] termchess + [workspace]
project/client/src/main.rs                prints version, exits 0
project/docs/plans/                       mirrored snapshot (see §2.7)
project/deploy/                           empty dirs + .gitkeep
```

Makefile targets (all mandatory): `help fmt lint test build e2e ci plans-sync dev smoke release`.

**Acceptance Criteria**

- `go build ./...` and `cargo build` succeed from a clean clone.
- `make lint` fails on a deliberately unformatted file; `make ci` runs fmt+lint+test+build.
- CI: Go 1.23, Rust stable pinned by `rust-toolchain.toml`, module/target caching, jobs
  `lint`, `test`, `build`; `cargo fmt --check` and `clippy -D warnings` enforced.
- `.gitignore` covers `/bin/`, `target/`, `*.db*`, `.env`, `dist/`, `result`, `*.cast.tmp`.
- Default branch `main`; protection documented in `docs/branch-protection.md`.
- `git ls-files` contains no `plans/` authoring files outside `docs/plans/`.

**Verification**

```bash
cd project && make ci && ./bin/chessd --version && ./client/target/debug/termchess --version
```

**Exact commit message**

```
chore(repo): scaffold monorepo, go module, cargo workspace, and CI

Creates the Makefile entry points, toolchain pins, lint configs, CI pipeline,
and minimal Go/Rust binaries so every later ticket starts from a green baseline.

Ticket: TICKET-01
```

---

### TICKET-02 — Versioned Wire Protocol, Shared Types, Golden Fixtures

- [ ] Status: `TODO` · **Commit:** `TBD`

| Field | Value |
|---|---|
| Milestone | M1 |
| Deps | 01 |
| Effort | 1.5 |
| Type | `feat(protocol)` |

**Scope / Files**

```
project/protocol/README.md  v1.schema.json  fixtures/*.json  examples/session.md
project/server/internal/protocol/{client_msg.go,server_event.go,codec.go,errors.go,protocol_test.go}
project/client/src/protocol/mod.rs
project/client/tests/protocol_conformance.rs
```

**Acceptance Criteria**

- Envelope exactly per `plans/00` §6.2 (`v`, `id?`, `type`, `ts?`, `payload`).
- All 12 headline messages plus v1 extras (`queue_leave`, `resume_match`, `request_draw`,
  `accept_draw`, `decline_draw`, `ping`/`pong`, `server_notice`, `opponent_reconnected`,
  `draw_offer`, friend-room events, `move_applied`).
- Go decoder dispatches on `type`; unknown type → typed error. Rust enum has an `Unknown(Value)`
  catch-all so forward compatibility is testable.
- Both languages parse every fixture; server events round-trip byte-stable under re-encode.
- Unknown fields ignored in both directions; `v: 2` → `unsupported_version`.
- Field names identical across Go/Rust/JSON (snake_case on the wire), asserted by a key-set test.

**Verification**

```bash
cd project && go test ./server/internal/protocol -v && \
(cd client && cargo test --test protocol_conformance)
```

**Exact commit message**

```
feat(protocol): add versioned websocket schema and Go/Rust bindings

Defines the v1 envelope, client messages, server events, error registry, and
shared golden fixtures consumed by both languages.

Ticket: TICKET-02
```

---

### TICKET-03 — Go Server Bootstrap: Config, Logging, Health, Graceful Shutdown

- [ ] Status: `TODO` · **Commit:** `TBD`

| Field | Value |
|---|---|
| Milestone | M1 |
| Deps | 01, 02 |
| Effort | 1.0 |
| Type | `feat(server)` |

**Scope / Files**

```
project/server/cmd/chessd/main.go
project/server/internal/config/config.go + config_test.go
project/server/internal/observability/{log.go,metrics.go,requestid.go}
project/server/internal/transport/ws/server.go   (healthz, version, metrics; /ws → 501)
project/server/cmd/chessd/healthcheck.go         (subcommand used by distroless HEALTHCHECK)
```

**Acceptance Criteria**

- Every variable in `plans/00` §8 parsed and validated; `TERMCHESS_ENV=prod` without
  `TERMCHESS_AUTH_SECRET` exits non-zero with an actionable message.
- Legacy `CHESS_*` aliases accepted with a deprecation warning (v0.x only).
- slog JSON in prod / text in dev; level from `TERMCHESS_LOG_LEVEL`; request IDs on HTTP paths.
- `GET /healthz` → `200 {"status":"ok","version":"…","db":"ok","uptime_s":N}`; `503` if the DB ping
  fails (DB may be a stub returning ok until TICKET-08, but the failure path must be coded).
- `GET /version` → `{"version","commit"}` from ldflags; `GET /metrics` exposes
  `chess_uptime_seconds`, `chess_ws_connections`.
- `SIGINT`/`SIGTERM` → stop accepting, 10 s drain, exit 0; second signal → exit 1.
- `chessd healthcheck` performs one HTTP GET to `127.0.0.1:$PORT/healthz` and exits 0/1.

**Verification**

```bash
cd project && go test ./server/internal/config ./server/internal/observability && \
(./bin/chessd & sleep 0.5; curl -sf localhost:8080/healthz; ./bin/chessd healthcheck; kill %1)
```

**Exact commit message**

```
feat(server): bootstrap chessd with config, logging, and health endpoints

Adds validated environment configuration, structured logging, Prometheus
counters, health/version endpoints, a distroless-safe healthcheck subcommand,
and graceful shutdown.

Ticket: TICKET-03
```

---

### TICKET-04 — Chess Primitives: Position, PieceFactory, Board, FEN

- [ ] Status: `TODO` · **Commit:** `TBD`

| Field | Value |
|---|---|
| Milestone | M2 |
| Deps | 02 |
| Effort | 2.0 |
| Type | `feat(engine)` |

**Scope / Files**

```
project/server/internal/chess/{position.go,piece.go,piece_factory.go,board.go,fen.go,zobrist.go}
+ corresponding *_test.go
project/server/internal/chess/testdata/fen/*.txt
```

Implements `plans/01` §2–§4: square math, validated factory, `[64]Piece` + `occupied` + `posIndex`,
castling rights, en-passant state, `KingSquare`, `PiecesOf`, `IsAttacked`, `Clone`, FEN.

**Acceptance Criteria**

- All 64 squares round-trip; invalid squares return `ErrBadSquare`.
- `NewPiece(None, _)` errors; all 12 valid combinations succeed.
- FEN corpus (start, Kiwipete, ep-pin, promotion, stalemate, checkmate) round-trips byte-exact.
- 20+ malformed FENs rejected with `*FENError` (no panic): rank/file counts, duplicate kings, pawn
  on rank 1/8, side-not-to-move in check, bad ep square, bad clocks.
- `IsAttacked` table tests cover all six attacker types and blockers.
- `Clone` is deep (mutating the clone leaves the original byte-identical).
- Zobrist incremental updates equal full recomputation under a fixed seed.

**Verification**

```bash
cd project/server && go test ./internal/chess -run 'TestSquare|TestPiece|TestFEN|TestBoard|TestZobrist' -v -cover
```

**Exact commit message**

```
feat(engine): add position, piece factory, board, and FEN support

Implements the 0..63 square model, validated piece construction, O(1)
occupancy/identity indexes, castling and en-passant state, and six-field FEN
parsing with a rejection corpus.

Ticket: TICKET-04
```

---

### TICKET-05 — Pseudo-Legal Move Generation (Castling, En Passant, Promotion)

- [ ] Status: `TODO` · **Commit:** `TBD`

| Field | Value |
|---|---|
| Milestone | M2 |
| Deps | 04 |
| Effort | 2.5 |
| Type | `feat(engine)` |

**Scope / Files**

```
project/server/internal/chess/{move.go,movegen.go,rays.go} + *_test.go
project/server/internal/chess/testdata/perft/
```

**Acceptance Criteria**

- `Move.UCI()` / `ParseUCI()` accept `e2e4`, `e7e8q`, `e1g1`; reject `e9e4`, `e2e2`, `e2e4k`.
- Pawn pushes/captures, en passant only when `HasEnPassant`, four promotion moves on the last rank.
- All pieces correct from corners/edges (counts compared to a brute-force reference on all 64
  origins).
- Castling only with right set, king/rook home, path empty (queenside includes `b1`).
- 20 moves from the start position for each side.
- `BenchmarkPseudoMoves` reports 0 allocs/op after warm-up.

**Verification**

```bash
cd project/server && go test ./internal/chess -run 'TestMove|TestPseudo|TestPerft' -v && \
go test ./internal/chess -bench BenchmarkPseudoMoves -benchmem -run '^$'
```

**Exact commit message**

```
feat(engine): generate pseudo-legal moves including castling, en passant, and promotion

Adds precomputed ray tables, per-piece generation, UCI parsing, and
allocation-free move generation from every origin square.

Ticket: TICKET-05
```

---

### TICKET-06 — Legality, Check/Mate/Stalemate, Draws, SAN, Scholar's Mate

- [ ] Status: `TODO` · **Commit:** `TBD`

| Field | Value |
|---|---|
| Milestone | M2 |
| Deps | 05 |
| Effort | 2.5 |
| Type | `feat(engine)` |

**Scope / Files**

```
project/server/internal/chess/{rules.go,status.go,san.go,game.go,errors.go} + *_test.go
```

**Acceptance Criteria**

- `LegalMoves` filters moves that leave the mover's king attacked (documented clone strategy).
- En-passant discovered check rejected; castling rejected when in check / through check / rights
  missing / path blocked (rook-attacked case still legal).
- `Status()` returns Check, Checkmate, Stalemate, DrawFiftyMove, DrawThreefold,
  DrawInsufficientMaterial, InProgress in the documented order.
- **Scholar's Mate passes exactly** (`1.e4 e5 2.Bc4 Nc6 3.Qh5 Nf6 4.Qxf7#`, final FEN asserted);
  Fool's Mate passes.
- SAN: disambiguation by file/rank/both, `O-O`, `O-O-O`, `exd5`, `e8=Q+`, `Qxf7#`;
  `ParseSAN` round-trips 100% of generated SAN over 200 random games.
- `Apply` is atomic: every rejected move leaves `FEN()` and history unchanged.
- Perft: start depth 1–4 = 20/400/8902/197281; Kiwipete 1–3 = 48/2039/97862.

**Verification**

```bash
cd project/server && go test ./internal/chess -run 'TestScholarsMate|TestFoolsMate|TestLegal|TestCastling|TestEnPassant|TestSAN|TestPerft' -v -cover
```

**Exact commit message**

```
feat(engine): enforce legal moves with check, mate, stalemate, and SAN

Adds king-safety filtering, castling transit checks, en-passant discovered
check handling, draw detection, SAN generation/parsing, and the Scholar's Mate
acceptance test.

Ticket: TICKET-06
```

---

### TICKET-07 — Match Domain: Turn Deque, Clocks, History, Resign, Elo, Mediator Contracts

- [ ] Status: `TODO` · **Commit:** `TBD`

| Field | Value |
|---|---|
| Milestone | M3 |
| Deps | 06 |
| Effort | 2.0 |
| Type | `feat(engine)` |

**Scope / Files**

```
project/server/internal/match/{match.go,deque.go,clock.go,elo.go,types.go,mediator.go} + *_test.go
```

No networking, no store. `ChatMediator`/`Colleague` interfaces are defined here (implemented in
TICKET-10); the emit sink is an injected function for tests.

**Acceptance Criteria**

- Deque `[White, Black]`; `Front()` is the mover; rotate per ply; wrong-colour move →
  `ErrNotYourTurn` with zero board mutation.
- `GameStatus` transitions exactly per `plans/02` §4.1; illegal transitions error.
- Clock: increment on switch, timeout at exactly 0, pause/resume with injected fake `now`.
- `Resign` → `Reason: Resignation`, winner = opponent, idempotent on repeat.
- History records `{Ply, SAN, UCI, MsSpent}`.
- Elo: 20-case table, K tiers 40/32/16, floor 100, `deltaA+deltaB ∈ {-1,0,1}`, draw symmetry.
- Idempotency cache replays the cached event for a repeated `msg_id` without re-applying.
- `go test -race` clean under a 100-goroutine `ApplyMove` stress test.

**Verification**

```bash
cd project/server && go test ./internal/match -race -v -cover && \
go test ./internal/match -run TestElo -v
```

**Exact commit message**

```
feat(engine): add match lifecycle, turn deque, clocks, elo, and mediator contracts

Introduces the Match state machine with deque turn ownership, Fischer clocks,
move history, resignation, idempotent replay, pure Elo math, and the chat
mediator interfaces.

Ticket: TICKET-07
```

---

### TICKET-08 — SQLite Persistence: Users, Sessions, Matches, Moves, Ratings

- [ ] Status: `TODO` · **Commit:** `TBD`

| Field | Value |
|---|---|
| Milestone | M3 |
| Deps | 07 |
| Effort | 2.0 |
| Type | `feat(store)` |

**Scope / Files**

```
project/server/internal/store/{store.go,sqlite.go,migrate.go,auth.go} + *_test.go
project/server/internal/store/migrations/0001_init.sql
```

Driver: `modernc.org/sqlite` (pure Go, static-friendly). Schema per `plans/02` §9.

**Acceptance Criteria**

- Migrations idempotent; `schema_version` recorded; `-count=2` produces no drift.
- `CreateOrGetUser` race-safe under concurrent calls (unique index + retry).
- Argon2id (`t=3,m=64MiB,p=4`), constant-time verify; unknown user and bad password indistinguishable.
- HMAC tokens `{uid,exp,jti}`, 30-day expiry, revocation honoured, tampering rejected.
- `RecordResult` writes match + moves + rating history + counters in one transaction; injected
  failure at any step rolls back everything.
- `RecentGames(user, n)` ordered by `ended_at DESC`.
- Temp DB per test; `-race` clean.

**Verification**

```bash
cd project/server && go test ./internal/store -race -v -cover && \
go test ./internal/store -run TestMigrate -count=2
```

**Exact commit message**

```
feat(store): add sqlite persistence for users, matches, moves, and ratings

Adds embedded migrations, Argon2id credentials, HMAC session tokens, recent
game queries, and an atomic result transaction covering ratings and moves.

Ticket: TICKET-08
```

---

### TICKET-09 — GameManager, Friend Rooms, Score-Based Matchmaking

- [ ] Status: `TODO` · **Commit:** `TBD`

| Field | Value |
|---|---|
| Milestone | M3 |
| Deps | 03, 07, 08 |
| Effort | 3.0 |
| Type | `feat(server)` |

**Scope / Files**

```
project/server/internal/match/{manager.go,room.go,sweeper.go,stats.go} + *_test.go
project/server/internal/matchmaking/{matchmaking.go,score_based.go,friend_code.go,tolerance.go} + *_test.go
```

**Acceptance Criteria**

- Registry is exactly `activeMatches`, `queues` (per time control), `friendRooms`, `userIndex`,
  `matchCounter`; counter monotonic and never reused.
- 100 concurrent enqueues with a stub strategy → exactly 50 matches, no duplicate user IDs, no
  stuck tickets.
- Score matching: tolerance 100→800 at 0/5/30/70 s; never mixes rated with unrated or different
  time controls; picks smallest delta; ties break on earliest enqueue then lexicographic ID;
  pure (input pool unchanged); 1000-ticket benchmark < 200 µs.
- Friend rooms: 6-char Crockford base32, collision retried, 15-min TTL, self-join rejected,
  third join rejected, expired rejected.
- Disconnect in queue removes the ticket within one sweep.
- `Shutdown(ctx)` aborts matches, emits `server_notice`, returns within the deadline.
- Lock discipline: store is never called while `manager.mu` is held (enforced by a fake that
  asserts); `go test -race` clean.

**Verification**

```bash
cd project/server && go test ./internal/match ./internal/matchmaking -race -v -cover && \
go test ./internal/matchmaking -bench BenchmarkFindMatch1000 -benchmem -run '^$'
```

**Exact commit message**

```
feat(server): add game manager, friend rooms, and score-based matchmaking

Implements the central orchestrator, expiring friend room codes, per-time-
control queues, and the pluggable strategy with wait-time tolerance expansion.

Ticket: TICKET-09
```

---

### TICKET-10 — Chat Mediator Implementation + WebSocket Transport + Router

- [ ] Status: `TODO` · **Commit:** `TBD`

| Field | Value |
|---|---|
| Milestone | M3 |
| Deps | 09 |
| Effort | 4.0 |
| Type | `feat(server)` |

**Scope / Files**

```
project/server/internal/match/{mediator_impl.go,chat.go} + mediator_test.go
project/server/internal/transport/ws/{server.go,session.go,router.go,ratelimit.go,origin.go} + *_test.go
project/server/cmd/chessd/main.go   (wire manager + ws server)
```

**Acceptance Criteria**

- `Match` implements `ChatMediator` (`SendMessage`, `AddUser`, `RemoveUser`); `Session` implements
  `Colleague`; `manager.go` contains zero `SendMessage` calls (grep test).
- Chat isolated per match (two concurrent matches, zero cross-talk), `seq` monotonic, history capped
  at 200, 500-rune clamp, ANSI/control stripped, 3 msg/s limit → `chat_rate_limited`.
- Auth paths: username-only creation, password, token; expired/tampered → `unauthorized`; 10 s auth
  deadline; 8 KiB frame cap → close `1009`; unknown type → `bad_request`; token bucket 20/s burst 40.
- `make_move` over the wire: legal → both players get `board_state_sync`; illegal → sender-only
  `illegal_move` with unchanged FEN; wrong turn → `not_your_turn`.
- Disconnect: peer gets `opponent_disconnected{grace_ms}`; reconnect within 30 s replays chat + sync;
  expiry → `game_over{reason:"abandonment"}` with rating persisted exactly once.
- `resign` → `game_over{reason:"resignation"}`.
- Two real `gorilla/websocket` clients complete Scholar's Mate through `httptest`; `goleak` clean.

**Verification**

```bash
cd project/server && go test ./internal/match ./internal/transport/ws -race -v -cover && \
go test ./test/e2e -run TestWebSocketGame -v
```

**Exact commit message**

```
feat(server): implement chat mediator and websocket session transport

Adds per-match mediated chat isolated to participants, session read/write
pumps with auth and rate limiting, the RPC router, reconnect grace handling,
and full wiring in chessd.

Ticket: TICKET-10
```

---

### TICKET-11 — TUI Foundation: TEA Runtime, Baked Server Config, Connect + Lobby

- [ ] Status: `TODO` · **Commit:** `TBD`

| Field | Value |
|---|---|
| Milestone | M4 |
| Deps | 02, 10 |
| Effort | 3.0 |
| Type | `feat(tui)` |

**Scope / Files**

```
project/client/{build.rs,Cargo.toml}   (build.rs bakes DEFAULT_SERVER_URL)
project/client/src/{main.rs,app.rs,model.rs,message.rs,update.rs,view.rs,command.rs,config.rs}
project/client/src/net/ws.rs + tests/net_test.rs
project/client/src/ui/{lobby.rs,status.rs,help.rs,theme.rs,widgets.rs}
project/client/tests/{update_test.rs,snapshot_test.rs}
```

**Acceptance Criteria**

- URL precedence exactly: `--server` → `TERMCHESS_SERVER` → `DEFAULT_SERVER_URL` (baked) →
  `ws://127.0.0.1:8080/ws`; `--show-config` prints URL, source, version, and target.
- A build with `TERMCHESS_DEFAULT_SERVER_URL=wss://example.test/ws` yields a binary whose
  `--show-config` reports that URL (asserted in a test that shells out to the built binary).
- Terminal setup/teardown panic-safe (raw mode + alternate screen restored on error/panic).
- TEA loop: 60 FPS target, 250 ms tick, ≤ 256 inbound messages per frame, zero IO on the UI thread.
- WS client: connect timeout 10 s, jittered backoff 0.5 s → 15 s, token persisted at `0600` under
  `~/.config/termchess/session.json`, clean shutdown via `Arc<AtomicBool>`.
- Lobby: rating/W-L-D, quick match with time control selector + rated toggle, queue spinner/elapsed/
  tolerance, friend-room create (code + share text) and join form, live match counter, help overlay,
  quit confirm; disconnected banner with retry countdown.
- Snapshot tests: connect, lobby idle, lobby queued, lobby error at 100×30 and 60×20.

**Verification**

```bash
cd project/client && cargo test && cargo clippy --all-targets -- -D warnings && \
TERMCHESS_DEFAULT_SERVER_URL=wss://example.test/ws cargo run -- --show-config | grep example.test
```

**Exact commit message**

```
feat(tui): add tea runtime, baked server config, and lobby screen

Implements the Elm-style update/view loop, compile-time default server URL with
flag/env overrides, the tokio websocket task with reconnect, and the connect
and lobby screens with queue and friend-room flows.

Ticket: TICKET-11
```

---

### TICKET-12 — Board Renderer, Vim Navigation, Algebraic Input, Move History

- [ ] Status: `TODO` · **Commit:** `TBD`

| Field | Value |
|---|---|
| Milestone | M4 |
| Deps | 11 |
| Effort | 3.5 |
| Type | `feat(tui)` |

**Scope / Files**

```
project/client/src/ui/{board.rs,history.rs} + tests
project/client/src/chess/{board.rs,input.rs} + tests/input_test.rs
project/client/src/update.rs   (cursor/selection/pending-move handlers)
```

**Acceptance Criteria**

- 8×8 render, correct orientation for both colours, `f` flips; cursor/algebraic mapping never
  desyncs (property test over 64 squares × 2 orientations).
- Unicode + ASCII glyph sets; `--ascii` / `TERMCHESS_ASCII=1`; `NO_COLOR` respected.
- Highlights: last move, selection, legal targets (dot/ring), check red, cursor reverse, pending dim,
  error flash ~600 ms.
- `hjkl`/arrows clamped, `H/J/K/L` jump 4; `Enter` select/move; illegal target flashes.
- Algebraic: `e2e4`, `e2-e4`, `e2 e4`, `O-O`, `O-O-O`, `0-0`, `e7e8q`, `Nf3`, `exd5`, `Qxf7#`;
  ambiguity shows candidates; invalid input never panics.
- Promotion overlay `q r b n` before send.
- History panel renders SAN pairs, scrolls, highlights current ply; captured tray + clocks update
  from sync; clock ticks locally per `plans/03` §10.
- Optimistic move overlay clears on sync and rolls back on `illegal_move`/`not_your_turn`.
- Board redraw benchmark < 4 ms; snapshots for start, check, promotion overlay.

**Verification**

```bash
cd project/client && cargo test --test input_test --test update_test --test snapshot_test && \
cargo bench --bench board_render
```

**Exact commit message**

```
feat(tui): render chessboard with vim and algebraic move input

Adds the board widget with orientation, highlights and glyph sets, the hjkl
cursor model, UCI/SAN resolution, promotion overlay, history panel, and
optimistic move confirmation.

Ticket: TICKET-12
```

---

### TICKET-13 — Chat Pane, Command Mode, Game Over, Reconnect UX

- [ ] Status: `TODO` · **Commit:** `TBD`

| Field | Value |
|---|---|
| Milestone | M4 |
| Deps | 12 |
| Effort | 2.5 |
| Type | `feat(tui)` |

**Scope / Files**

```
project/client/src/ui/{chat.rs,status.rs,help.rs} + tests
project/client/src/update.rs   (focus/mode state machine, command dispatch)
project/client/src/net/ws.rs   (resume_match on reconnect)
```

**Acceptance Criteria**

- Focus machine: `Tab` board↔chat; `hjkl` type while composing; mode indicator changes colour;
  `Esc` returns; exhaustive transition test (3 modes × focus sources).
- Chat: 200-message ring, unread badge when scrolled up, auto-scroll only at bottom, system messages
  styled, per-user colour hash stable, local timestamps, failed send restores the draft.
- `:` palette with fuzzy match: `resign`, `quit`, `draw`, `flip`, `ascii`, `help`, `reconnect`,
  `debug`; unknown command shows an inline error; `Esc` cancels.
- `:resign` / `q` confirm overlay (`y` sends, `n` cancels).
- `game_over` overlay: result, reason, final move, rating delta, `r` rematch / `l` lobby.
- Reconnect: auto `resume_match`, board + chat backfill, banner with attempt count, `r` retry.
- Help overlay lists every binding from `plans/03` §6 and is reachable from lobby and match.
- Snapshots: chat focused, palette, resign confirm, game over, reconnect banner.

**Verification**

```bash
cd project/client && cargo test && cargo clippy --all-targets -- -D warnings
```

**Exact commit message**

```
feat(tui): add chat pane, command mode, and reconnect handling

Adds the board/chat focus machine, mediated chat rendering with unread and
scroll behaviour, the command palette with resign/quit confirmation, the game
over overlay, and resume-on-reconnect UX.

Ticket: TICKET-13
```

---

### TICKET-14 — Client CLI, Themes, Accessibility, Protocol & Snapshot Hardening

- [ ] Status: `TODO` · **Commit:** `TBD`

| Field | Value |
|---|---|
| Milestone | M4 |
| Deps | 13 |
| Effort | 1.5 |
| Type | `feat(tui)` |

**Scope / Files**

```
project/client/src/{main.rs,config.rs,ui/theme.rs,ui/widgets.rs}
project/client/tests/{protocol_conformance.rs,snapshot_test.rs,input_test.rs}
project/docs/keybindings.md
```

**Acceptance Criteria**

- `--help`, `--version` (includes commit + baked URL), `--show-config`, `--server`, `--username`,
  `--ascii`, `--theme <name>`, `--no-token`, `--debug` all documented and covered by a CLI test
  (`assert_cmd`).
- Config file `~/.config/termchess/config.toml` (optional) respects the same precedence; malformed
  config produces a warning and falls back, never a crash.
- Terminal-size guard: < 60×20 renders a "terminal too small" panel instead of panicking; resizing
  restores layout.
- `NO_COLOR` / `TERMCHESS_COLOR=never` → mono theme; verified by snapshot.
- Panic hook restores the terminal and writes a log at `~/.cache/termchess/crash.log`.
- Full snapshot suite: every screen at 100×30 and 60×20; regeneration requires
  `UPDATE_SNAPSHOTS=1` and a reviewed diff.
- `cargo test` runs the protocol conformance suite against the shared fixtures.

**Verification**

```bash
cd project/client && cargo test --all-targets && cargo clippy --all-targets -- -D warnings && \
cargo run -- --version && cargo run -- --show-config
```

**Exact commit message**

```
feat(tui): add cli config, glyph themes, and snapshot test suite

Finalizes command-line and config-file precedence, ASCII/mono accessibility
themes, small-terminal guards, crash-safe teardown, and the full snapshot and
protocol conformance suites.

Ticket: TICKET-14
```

---

### TICKET-15 — End-to-End Integration: Matchmaking, Chat, Penalties, Reconnection

- [ ] Status: `TODO` · **Commit:** `TBD`

| Field | Value |
|---|---|
| Milestone | M5 |
| Deps | 10, 14 |
| Effort | 3.0 |
| Type | `test(e2e)` |

**Scope / Files**

```
project/server/test/e2e/{harness.go,client.go,matchmaking_test.go,game_test.go,chat_test.go,reconnect_test.go,penalty_test.go}
project/server/test/e2e/cmd/smokeclient/main.go
project/client/tests/e2e_smoke.rs
project/Makefile   (make e2e = -race -count=1)
```

**Acceptance Criteria**

- Harness boots a real server on a random port with a temp DB; `goleak` verifies no leaks; cleanup
  always runs.
- Matchmaking: two clients within tolerance get `match_found` with opposite colours in < 2 s.
- Full game: Scholar's Mate over the wire; identical `board_state_sync` to both; final
  `game_over{checkmate}`; ratings updated exactly once in SQLite.
- Chat isolation: two concurrent matches, each message reaches exactly its two participants,
  `seq` strictly increasing.
- Illegal move + wrong turn: sender-only `error`, next sync FEN unchanged.
- Reconnect: kill a socket, peer sees `opponent_disconnected`, reconnect replays history, clock
  resumes with correct remaining time.
- Abandonment: no reconnect → after grace, `game_over{abandonment}` and a single persisted penalty.
- Friend room: create/join, one move, resign; code cannot be reused.
- `make e2e` runs in CI and finishes < 90 s.

**Verification**

```bash
cd project && make e2e && cd server && go test -race -count=1 ./test/e2e/... -v
```

**Exact commit message**

```
test(e2e): add integration harness for matchmaking, moves, chat, and penalties

Boots a real server with headless clients to verify pairing, full-game rule
enforcement over the wire, chat isolation, reconnect recovery, and abandonment
penalties.

Ticket: TICKET-15
```

---

### TICKET-16 — Hardening, Load Benchmarks, UX Polish

- [ ] Status: `TODO` · **Commit:** `TBD`

| Field | Value |
|---|---|
| Milestone | M5 |
| Deps | 15 |
| Effort | 2.5 |
| Type | `chore(hardening)` |

**Scope / Files**

```
project/server/internal/... (targeted fixes only)
project/server/bench/{load_test.go,loadclient/main.go}
project/docs/perf.md
project/client/src/ui/* (polish)  project/docs/assets/*.cast
project/CHANGELOG.md
```

**Acceptance Criteria**

- `go test -race ./...` and `cargo test` green with `-count=5` for flaky-latency tests.
- Fix every finding from `go vet`, `golangci-lint`, `clippy -D warnings`, `govulncheck`,
  `cargo audit`, `cargo deny`.
- Load test: 200 simulated matches, 400 sockets; p99 move-broadcast < 50 ms on localhost; memory
  < 400 MB; zero goroutine growth over 10 min (recorded in `docs/perf.md`).
- TUI polish: consistent padding, no flicker on rapid syncs, spinner while awaiting server, and a
  "slow connection" hint after 2 s.
- Accessibility pass: every action reachable by keyboard; help text covers all bindings.
- `docs/assets/` contains an asciinema cast of a full game; README links to it.
- `CHANGELOG.md` has an `Unreleased` section summarising M1–M5.

**Verification**

```bash
cd project && make ci && \
go test ./server/bench -bench BenchmarkMatchLoad -run '^$' -benchtime 30s && \
cargo test --all-targets
```

**Exact commit message**

```
chore(hardening): fix race findings, add load benchmarks, and polish tui ux

Resolves audit findings, adds a 200-match load benchmark with recorded p99
latency, and applies the keyboard/visual polish pass ahead of deployment.

Ticket: TICKET-16
```

---

### TICKET-17 — Distroless Dockerfile + Fly.io (`bom`) + Railway Configs

- [ ] Status: `TODO` · **Commit:** `TBD`

| Field | Value |
|---|---|
| Milestone | M6 |
| Deps | 16 |
| Effort | 2.0 |
| Type | `deploy` |

**Scope / Files**

```
project/Dockerfile  .dockerignore
project/deploy/fly/fly.toml
project/deploy/railway/railway.json
project/deploy/smoke/smoke.sh
project/.github/workflows/deploy.yml      (image build + push to ghcr, manual fly deploy)
project/docs/deployment.md                (short pointer to plans/05)
```

Follow `plans/05` §2–§4 exactly: multi-stage → distroless `nonroot`, `CGO_ENABLED=0`, volume at
`/data`, health check `/healthz`, `force_https = true`, `min_machines_running = 1`,
`auto_stop_machines = false`, `primary_region = "bom"`, `fly scale count 1`.

**Acceptance Criteria**

- `docker build` succeeds; image < 40 MB; runs as non-root; `docker run` + `curl /healthz` returns
  200; the container starts without a shell.
- `fly config validate --config deploy/fly/fly.toml` passes; the file contains the `bom` region,
  the `chess_data` mount, the health check, and `force_https`.
- A `wss://` two-client smoke against the deployed app completes one move (documented command,
  output pasted into the PR).
- Railway config pins `numReplicas: 1` and the `/healthz` check.
- No secret is present in the image or the repo (`docker history`, grep).
- `deploy/smoke/smoke.sh` exits non-zero on any failed step and is executable.

**Verification**

```bash
cd project && docker build -t termchess-server:dev . && \
docker run --rm -d -p 18080:8080 --name tc-smoke -e TERMCHESS_ENV=prod \
  -e TERMCHESS_AUTH_SECRET=dev-secret termchess-server:dev && sleep 1 && \
curl -sf localhost:18080/healthz && docker rm -f tc-smoke && \
fly config validate --config deploy/fly/fly.toml && \
bash deploy/smoke/smoke.sh http://localhost:18080
```

**Exact commit message**

```
deploy: add distroless image with fly.io and railway configs

Packages chessd as a non-root distroless container and adds Mumbai-region
Fly.io and Railway deployment configs with volume, health checks, forced TLS,
and a post-deploy smoke script.

Ticket: TICKET-17
```

---

### TICKET-18 — `cargo-dist` Release Automation (musl, macOS, Windows + installers)

- [ ] Status: `TODO` · **Commit:** `TBD`

| Field | Value |
|---|---|
| Milestone | M6 |
| Deps | 17 |
| Effort | 2.0 |
| Type | `ci(release)` |

**Scope / Files**

```
project/dist-workspace.toml
project/.github/workflows/release.yml     (generated by cargo-dist; do not hand-edit)
project/client/Cargo.toml                 (description, license, repository, keywords, rust-version)
project/client/build.rs                   (bake DEFAULT_SERVER_URL; already in 11)
project/docs/release.md
```

Config per `plans/05` §5.2: targets `x86_64/aarch64-unknown-linux-musl`, `x86_64/aarch64-apple-darwin`,
`x86_64-pc-windows-msvc`; installers `shell`, `powershell`, `homebrew`; `pr-run-mode = "plan"`;
`[dist.env] TERMCHESS_DEFAULT_SERVER_URL = "wss://termchess.fly.dev/ws"`.

**Acceptance Criteria**

- `cargo dist plan` lists all five targets and the three installers with no warnings.
- `cargo dist build --artifacts=local` produces each archive + `.sha256` locally for the host.
- The workflow triggers on `v*` tags only, runs the full test suite first, and uploads all artifacts
  to a GitHub Release.
- Installer scripts are generated and reference immutable release URLs.
- A canary tag (`v0.0.0-test`) produces a complete release; the release body notes the baked server
  URL and the minimum supported server version.
- A musl binary runs on `alpine:3.20` (`docker run --rm -v ... alpine ./termchess --version`).
- A build with `TERMCHESS_DEFAULT_SERVER_URL=ws://localhost:8080/ws` fails the release assertion
  step (prod must bake `wss://`).

**Verification**

```bash
cd project && cargo dist plan && cargo dist build --artifacts=local && \
git tag v0.0.0-test && git push origin v0.0.0-test && gh run watch && gh release view v0.0.0-test
```

**Exact commit message**

```
ci(release): add cargo-dist cross-platform builds and installers

Adds tag-triggered static musl, macOS, and Windows builds with checksummed
archives, shell and PowerShell installers, and the baked production
DEFAULT_SERVER_URL.

Ticket: TICKET-18
```

---

### TICKET-19 — Package Managers: crates.io, Homebrew Tap, AUR, Nix Flake

- [ ] Status: `TODO` · **Commit:** `TBD`

| Field | Value |
|---|---|
| Milestone | M6 |
| Deps | 18 |
| Effort | 2.0 |
| Type | `chore(dist)` |

**Scope / Files**

```
project/client/Cargo.toml                 (publish metadata, include/exclude, docs.rs config)
project/flake.nix  flake.lock
project/packaging/aur/PKGBUILD  packaging/aur/.SRCINFO.template
project/packaging/homebrew/termchess.rb.example
project/.github/workflows/publish.yml     (crates.io on tag, gated by secret)
project/docs/install.md
```

**Acceptance Criteria**

- `cargo publish --dry-run -p termchess` succeeds; `cargo package --list` contains only source,
  `Cargo.toml`, `build.rs`, README, and LICENSE (no tests fixtures beyond need, no `target/`).
- crates.io publish job runs on `v*` tags, requires `CARGO_REGISTRY_TOKEN`, and is skipped if the
  version already exists (idempotent).
- Homebrew: `brew audit --strict --online termchess` passes on the generated formula; `brew
  install termchess` from the tap installs the right per-OS binary and `brew test` passes.
- AUR: `makepkg --printsrcinfo` is deterministic; `namcap PKGBUILD` clean; `makepkg -si` in a clean
  chroot installs and `termchess --version` works; the `-bin` package provides/conflicts with
  `termchess`.
- Nix: `nix flake check`, `nix build .#`, and `nix run .# -- --version` succeed; `nix develop`
  provides cargo/rustc/clippy.
- `curl -fsSL <installer> | sh` installs to `${TERMCHESS_INSTALL_DIR:-$HOME/.local/bin}` and
  verifies the checksum.
- `docs/install.md` lists every channel with a copy-paste command and the version it currently
  serves.

**Verification**

```bash
cd project && cargo publish --dry-run -p termchess && \
nix flake check && nix build .# && \
(cd packaging/aur && makepkg --printsrcinfo | diff - .SRCINFO.template) && \
bash -n <(curl -fsSL https://github.com/termchess/chess/releases/latest/download/termchess-installer.sh)
```

**Exact commit message**

```
chore(dist): publish to crates.io, homebrew, aur, and nix flake

Adds publish metadata, the Nix flake, AUR -bin packaging, the Homebrew formula
template, and the tag-gated crates.io workflow with install documentation.

Ticket: TICKET-19
```

---

### TICKET-20 — Optional SSH TUI Gateway + Production Smoke Suite

- [ ] Status: `TODO` · **Commit:** `TBD`

| Field | Value |
|---|---|
| Milestone | M6 |
| Deps | 19 |
| Effort | 2.5 |
| Type | `feat(gateway)` |

**Scope / Files**

```
project/server/internal/gateway/{server.go,session.go,pty.go} + *_test.go
project/server/cmd/chessd-ssh/main.go        (optional binary; build tag `gateway`)
project/deploy/smoke/{smoke.sh,smoke_test.sh,README.md}
project/scripts/backup.sh
project/docs/ops-runbook.md
```

The gateway is **optional and opt-in**: it exposes the TUI over SSH (`wish`-style) for zero-install
play (`ssh play.termchess.dev`) by spawning the local `termchess` binary under a PTY, or by proxying
to the hosted WebSocket with `russh`. It must never be required for normal operation and must not
weaken auth.

**Acceptance Criteria**

- Build-tagged: default `go build ./...` does not include the gateway; `go build -tags gateway`
  does.
- `ssh -p 2222 localhost` (dev) opens the TUI in a PTY with correct window resize, color, and
  keyboard passthrough; `Ctrl-C`/`exit` terminates cleanly; no orphan PTY processes (`goleak` +
  `ps` check).
- Gateway enforces a per-IP connection cap and idle timeout; it does not bypass `auth`.
- `deploy/smoke/smoke.sh` covers: `/healthz`, `/version`, WS upgrade 101, and a headless two-client
  match against the target URL; exits non-zero on the first failure; prints a pass/fail summary.
- `scripts/backup.sh` creates a consistent SQLite backup and prunes to 7 daily files; documented in
  the ops runbook with a restore drill.
- Production checklist executed and attached to the release issue: TLS `wss://`, two distinct
  networks, chat isolation, resign, reconnect, abandonment penalty, `/metrics` scrape.
- README "zero-install" section shows the `ssh` command (marked experimental).

**Verification**

```bash
cd project && go build -tags gateway ./server/... && \
go test ./server/internal/gateway/... -race && \
go test ./server/test/e2e/... -run TestSmokeScript -v && \
TERMCHESS_SMOKE_URL=https://termchess.fly.dev bash deploy/smoke/smoke.sh
```

**Exact commit message**

```
feat(gateway): add optional ssh tui gateway and production smoke suite

Adds a build-tagged SSH/PTY gateway for zero-install play plus the deploy smoke
script, consistent SQLite backup job, and the production verification runbook.

Ticket: TICKET-20
```

---

### TICKET-21 — Pure Go Bot Search Engine (`server/internal/bot/engine/`)

- [ ] Status: `TODO` · **Commit:** `TBD`

| Field | Value |
|---|---|
| Milestone | M7 |
| Deps | 06 (chess rules/legality), 07 (match domain) |
| Effort | 3.0 |
| Type | `feat(engine)` |

**Scope / Files**

```
project/server/internal/bot/engine/{search.go,eval.go,quiesce.go,tt.go,book.go,types.go} + *_test.go
project/server/internal/bot/{engine_test.go}
```

No networking, no store, no `time.Now()` — clocks are injected via `now func() time.Time`. Implements `plans/06` §3.4/§4.

**Acceptance Criteria**

- `Searcher.BestMove(ctx, pos, legal, ply)` returns a UCI string from `legal`, think time ≤ `ThinkMs`, and honors `ctx.Done()` at every node (stops within the deadline).
- Alpha-beta Negamax with iterative deepening, quiescence search (captures/checks until quiet), and a ≤ 4 MB transposition table.
- Piece-square tables + `EvalWeights` feed static evaluation and move ordering (MVV-LVA captures first, then quiet moves by history).
- `BenchmarkNegamax` and `BenchmarkQuiescence` < 1 ms/op on the start position, 0 allocs/op after warm-up.
- `go test -race` clean under a 100-concurrent-search stress test; `goleak` clean.

**Verification**

```bash
cd project/server && go test ./internal/bot/engine -race -v -cover && \
go test ./internal/bot/engine -bench 'BenchmarkNegamax|BenchmarkQuiescence' -benchmem -run '^$'
```

**Exact commit message**

```
feat(engine): add pure Go bot search engine with alpha-beta, quiescence, and time budget

Implements Negamax with iterative deepening, quiescence search, transposition
table, piece-square tables, and strict context/time cancellation in
server/internal/bot/engine.

Ticket: TICKET-21
```

---

### TICKET-22 — Legend Personalities & Opening Books (`Tal`, `Karpov`, `Fischer`, `Carlsen`, `Anand`, `Morphy`)

- [ ] Status: `TODO` · **Commit:** `TBD`

| Field | Value |
|---|---|
| Milestone | M7 |
| Deps | 21 |
| Effort | 2.5 |
| Type | `feat(engine)` |

**Scope / Files**

```
project/server/internal/bot/{personality.go,eval_weights.go,opening_book.go} + *_test.go
```

Six Champion personalities per `plans/06` §4, each with `EvalWeights`, a static 3–6 ply ECO opening book, depth/think-time/noise budget, and ELO-scaled strength.

**Acceptance Criteria**

- Six personalities registered: `tal`, `karpov`, `fischer`, `carlsen`, `anand`, `morphy` with distinct `EvalWeights` and opening books (Tal: Sicilian/KID sac-friendly; Karpov: Caro-Kann/QGM prophylaxis; Fischer: Ruy Lopez/Najdorf bishop-pair/open-file; Carlsen: balanced + endgame king/anti-draw; Anand: fast think-time + coordination; Morphy: gambit-friendly rapid development).
- ELO-adaptive strength table (depth/think/noise vs human rating band) implemented; a 1000-rated player is not crushed instantly, a 2000+-rated player gets a real fight.
- Style-differentiation unit tests: given identical tactical vs positional test FENs, Tal and Karpov evaluate/rank candidate moves differently (asserted by move ranking, not just score).
- `EvalWeights` and `OpeningBook` are pure data — no `net`, `database/sql`, `os`, `log`, or `time.Now()`.

**Verification**

```bash
cd project/server && go test ./internal/bot -race -run 'TestPersonality|TestStyle|TestEval|TestOpening' -v -cover
```

**Exact commit message**

```
feat(engine): add six Champion legend personalities with ELO-scaled strength

Adds Tal, Karpov, Fischer, Carlsen, Anand, and Morphy evaluation weights,
opening books, think-time pacing, and style-differentiation tests proving
each Champion plays a measurably different style.

Ticket: TICKET-22
```

---

### TICKET-23 — `BotColleague`, In-Character Chat Quips, & `GameManager` Empty-Queue Fallback + `create_bot_match`

- [ ] Status: `TODO` · **Commit:** `TBD`

| Field | Value |
|---|---|
| Milestone | M7 |
| Deps | 09 (GameManager), 10 (ChatMediator/Colleague), 21, 22 |
| Effort | 3.5 |
| Type | `feat(server)` |

**Scope / Files**

```
project/server/internal/bot/{colleague.go,quips.go} + *_test.go
project/server/internal/match/{manager.go,sweeper.go}      (fallback timer, create_bot_match wiring)
project/server/internal/transport/ws/router.go             (create_bot_match RPC, allow_bot_fallback on queue_join)
project/server/internal/match/mediator.go                  (ChatMediator unchanged; BotColleague participates)
```

Implements `plans/06` §2.2/§3.3/§5/§6/§7. `Match` contains zero `if isBot` branches (grep test).

**Acceptance Criteria**

- `BotColleague` implements `match.Colleague` (`UserID()`, `Color()`, `Deliver(ServerEvent)`) — compile-time interface assertion.
- `BotColleague` participates in `ChatMediator`: sends opening greeting, after a sacrifice/blunder/check, and `gg` on game over, with strict rate limits (≤ 1 quip per 30 s per match, ≤ 3 per game).
- Empty-queue fallback: Quick Match queue timeout at `TERMCHESS_BOT_FALLBACK_MS` (default `12000` ms) with no human match → `match_found{opponent:{is_bot:true, legend_id, style_tag}}`; bot matched to the human's rating band.
- `create_bot_match { legend_id, time_control, color_pref }` RPC starts a bot game immediately; `queue_join` gains optional `allow_bot_fallback` (default `true`).
- Bot matches default to `rated: false`, tagged `is_bot: true` in `match_found` and the `matches` table.
- Worker semaphore caps concurrent bot searches (default 4 on 1 vCPU); search `context.Context` cancelled on resign/disconnect/timeout/`GameManager.Shutdown(ctx)`; `Shutdown(ctx)` waits for active bot searches via `sync.WaitGroup` before returning.
- `go test -race` clean; `goleak` verifies zero leaked goroutines after every bot-match test.

**Verification**

```bash
cd project/server && go test ./internal/bot ./internal/match ./internal/transport/ws -race -v -cover && \
go test ./internal/bot -run TestGoleak -v
```

**Exact commit message**

```
feat(server): add BotColleague, in-character chat quips, and empty-queue bot fallback

Introduces a match.Colleague adapter so Match plays bots identically to humans,
rate-limited in-character Champion quips, TERMCHESS_BOT_FALLBACK_MS auto-pairing,
and the create_bot_match RPC with unrated bot matches.

Ticket: TICKET-23
```

---

### TICKET-24 — Protocol v1 Additive Extensions + Rust TUI `Play vs Legend`, `[BOT]` Badge, Thinking Indicator

- [ ] Status: `TODO` · **Commit:** `TBD`

| Field | Value |
|---|---|
| Milestone | M7 |
| Deps | 14 (TUI polish), 23 |
| Effort | 3.0 |
| Type | `feat(protocol)` / `feat(tui)` |

**Scope / Files**

```
project/server/internal/protocol/{client_msg.go,server_event.go} + protocol_test.go
project/client/src/protocol/mod.rs
project/client/src/ui/lobby.rs   (Play vs Legend row, Legend selector, h/l colour/difficulty)
project/client/src/ui/status.rs  ([BOT · Tal] badge + "Tal is thinking…" indicator)
project/client/src/update.rs     (create_bot_match dispatch, is_bot handling)
project/client/tests/{protocol_conformance.rs,snapshot_test.rs,update_test.rs}
```

Additive fields only — wire `v: 1` preserved; existing envelopes round-trip unchanged.

**Acceptance Criteria**

- `match_found` payload gains optional `opponent.{is_bot, legend_id, style_tag}`; `auth_ok` gains optional `legend_roster[{id,name,tag,style_tag,openings[]}]` (or a `list_legends` request).
- Client → Server: `create_bot_match { legend_id, time_control, color_pref }`; `queue_join` gains optional `allow_bot_fallback` (default `true`).
- Unknown/new fields ignored in both directions (forward-compatible catch-all).
- TUI Lobby: `Play vs Legend` row; `j/k` pick a Champion; `h/l` pick colour/difficulty; `Enter` sends `create_bot_match` and enters `Screen::Match`.
- Match header shows `[BOT · Tal]` badge when `opponent.is_bot`; thinking indicator (`Tal is thinking…`) while the bot searches.
- Protocol conformance suite passes against shared fixtures; snapshot tests for `Play vs Legend`, `[BOT]` badge, thinking indicator at 100×30 and 60×20.
- `cargo fmt --check` and `clippy -D warnings` clean; `cargo test` green.

**Verification**

```bash
cd project && go test ./server/internal/protocol -v && \
(cd client && cargo test && cargo clippy --all-targets -- -D warnings)
```

**Exact commit message**

```
feat(protocol, tui): add bot match protocol extensions and Play vs Legend TUI

Adds additive is_bot/legend_id/style_tag fields to match_found, the
create_bot_match RPC, the Play vs Legend Lobby selector, the [BOT] header
badge, and the bot thinking indicator.

Ticket: TICKET-24
```

---

### TICKET-25 — End-to-End Bot Integration Tests & README/docs Update

- [ ] Status: `TODO` · **Commit:** `TBD`

| Field | Value |
|---|---|
| Milestone | M7 |
| Deps | 15 (E2E harness), 24 |
| Effort | 2.5 |
| Type | `test(e2e)` |

**Scope / Files**

```
project/server/test/e2e/{bot_test.go}      (empty-queue fallback + human-vs-Legend game + resign/shutdown cancellation)
project/server/test/e2e/cmd/smokeclient/main.go   (optional headless bot client)
project/docs/install.md   (bot fallback note)
project/README.md         (one-line note, optional)
project/CHANGELOG.md      (M7 entry)
```

**Acceptance Criteria**

- `TestBotFallbackAndLegendGame`: two-headless-client E2E where the queue times out → bot fallback with `is_bot:true`; full human-vs-Legend game completes over WebSockets with the bot moving within its budget; `game_over` emitted correctly; ratings not affected (unrated).
- `TestBotResignCancellation`: human resigns mid-bot-search → search context cancelled, no goroutine leak, `goleak` clean.
- `TestBotShutdownCancellation`: `GameManager.Shutdown(ctx)` with an in-flight bot search → search cancelled, `Shutdown` returns within deadline, `goleak` clean.
- `make e2e` runs `< 90 s` with `-race` and zero goroutine leaks (bot tests included in the race count).
- `docs/install.md` notes bot fallback is opt-in via `allow_bot_fallback`; README one-line note; `CHANGELOG.md` M7 entry added.

**Verification**

```bash
cd project && make e2e && \
cd server && go test -race -count=1 ./test/e2e/... -run 'TestBot' -v && \
go test -race -count=1 ./test/e2e/... -v | tail -3
```

**Exact commit message**

```
test(e2e): add end-to-end bot integration tests and docs

Adds empty-queue fallback, full human-vs-Legend games, and
resign/shutdown cancellation tests to make e2e, plus install/README/CHANGELOG
notes for Champion bots.

Ticket: TICKET-25
```


---

## 5. Risk Register

| Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|
| Perft mismatch (castling/ep bug) | Medium | High | Perft gate at TICKET-06; clone-based legality; known-position corpus |
| Lock inversion manager ↔ match | Medium | High | Documented total lock order; `-race`; store-never-under-lock test |
| Chat leaks across matches | Low | High | Recipients derived from match-local state; cross-talk e2e test |
| Slow consumer memory growth | Medium | Medium | Bounded queue (128) + drop-and-close; 8 KiB read limit |
| Client desync after reconnect | Medium | Medium | Server always sends full sync; client discards local board on sync |
| SQLite write contention | Medium | Medium | WAL + busy_timeout; single writer; Postgres is a v1.1 path |
| Two replicas on one volume (Railway/Fly) | Medium | High | Pin replicas = 1; post-deploy assertion; volume lock test |
| Baked URL drift between client/server versions | Medium | Medium | `--show-config`; release assertion on `wss://`; protocol version negotiation |
| supply-chain compromise of release artifacts | Low | High | Checksummed installers, pinned base digests, `cargo deny`/`govulncheck` |
| Deploy during live games | Medium | Medium | Announce, drain signal, `kill_timeout`, accept short downtime pre-1.0 |
| Bot search starves human matches on 1 vCPU | Medium | High | Worker semaphore cap; bounded ThinkMs; `-race`/load e2e |
| Goroutine leak on disconnect mid-bot-search | Low | High | `context.WithCancel` + `WaitGroup` in `Shutdown`; `goleak` gate |
| Personality differences too subtle | Medium | Medium | Style-differentiation unit tests on tactical vs positional FENs |
| Rated Elo farming vs bots | Medium | High | Bot matches unrated by default; `is_bot` tagged in DB; operator opt-in |
| `Match` gains `isBot` branches | Low | High | Compile-time interface assertion; code review rule |

---

## 6. Final Release Checklist (v0.1.0)

- [ ] All 20 tickets merged; each commit carries `Ticket: TICKET-NN`.
- [ ] `git log --oneline main` shows 21 commits (plans snapshot + 20 tickets).
- [ ] `make ci` green on a clean clone.
- [ ] `go test -race ./...` and `cargo test --all-targets` green on Linux and macOS CI.
- [ ] `docker build` + `/healthz` + `wss://` smoke against Fly `bom`.
- [ ] `cargo dist plan` artifact matrix approved; `v0.1.0` tag publishes all targets and installers.
- [ ] `cargo install termchess@0.1.0`, `brew install termchess`, `yay -S termchess-bin`,
      `nix run github:termchess/chess` each verified once.
- [ ] README install matrix matches the actual published versions.
- [ ] `plans/04` fully checked off with SHAs; `CHANGELOG.md` dated.
- [ ] Backup + restore drill executed; ops runbook signed off.
- [ ] All 25 tickets merged; each commit carries `Ticket: TICKET-NN`.
- [ ] `git log --oneline main` shows 26 commits (plans snapshot + 25 tickets).
- [ ] Bot fallback: `TestBotFallbackAndLegendGame` green under `-race` + `goleak`.
- [ ] Style-differentiation tests prove Tal ≠ Karpov on identical tactical/positional FENs.

---

## 7. Traceability to the Brief

| Brief requirement | Ticket(s) |
|---|---|
| Monorepo, Go module, Cargo workspace, shared protocol | 01, 02 |
| `Board`, `PieceFactory`, `StandardRules`, Scholar's Mate | 04–06 |
| `GameManager`, `ScoreBasedMatching`, friend rooms | 09 |
| `Match` as `ChatMediator`, `Colleague` isolation | 07, 10 |
| Turn deque, `GameStatus`, quit penalties, Elo | 07, 09, 10 |
| SQLite persistence | 08 |
| WebSocket server | 10 |
| TUI: lobby, board, Vim + algebraic, chat, baked URL + overrides | 11–14 |
| E2E, reconnection/quit penalties, TUI polish | 15, 16 |
| Distroless Docker, Fly `bom`, Railway | 17 |
| `cargo-dist` cross-platform releases | 18 |
| crates.io / Homebrew / AUR / Nix | 19 |
| SSH gateway + production smoke | 20 |
| Bot search engine + six Champion personalities | 21, 22 |
| BotColleague + empty-queue fallback + `create_bot_match` | 23 |
| Protocol extensions + TUI `Play vs Legend` / `[BOT]` badge / thinking indicator | 24 |
| E2E bot integration tests | 25 |
| Atomic commits, modular files, plans-first | §2 |
