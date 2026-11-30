# ♟ termchess

**chess.com in your terminal.** A fast, keyboard-driven online chess platform for people who
live in a shell. Rust `ratatui` clients, an authoritative Go WebSocket server, live matchmaking,
friend rooms, and in-match chat — no browser, no mouse, no Electron.

```
┌ magnus_fan 1495 ──────────────────────────────── 09:57  ● live ────┐
│ ┌ Board ─────────────────────────┐ ┌ Moves ──────────────────────┐ │
│ │   a  b  c  d  e  f  g  h       │ │ 1. e4      e5               │ │
│ │ 8 ♜ ♞ ♝ ♛ ♚ ♝ ♞ ♜  8          │ │ 2. Bc4     Nc6              │ │
│ │ 7 ♟ ♟ ♟ ♟ ♟ ♟ ♟ ♟  7          │ │ 3. Qh5     Nf6??            │ │
│ │ 6 · · · · · · · ·  6          │ │ 4. Qxf7#                    │ │
│ │ 5 · · · · · · · ·  5          │ │                             │ │
│ │ 4 · · · · ♙ · · ·  4          │ │ white 09:57   black 09:41   │ │
│ │ 3 · · · · · · · ·  3          │ │                             │ │
│ │ 2 ♙ ♙ ♙ ♙ · ♙ ♙ ♙  2          │ │ captured  ♟        ♙        │ │
│ │ 1 ♖ ♘ ♗ ♕ ♔ ♗ ♘ ♖  1          │ │                             │ │
│ │   a  b  c  d  e  f  g  h       │ └─────────────────────────────┘ │
│ └────────────────────────────────┘ ┌ Chat ───────────────────────┐ │
│                                    │ magnus_fan  gl hf           │ │
│                                    │ sachin      gl!             │ │
│                                    │ > _                         │ │
│                                    └─────────────────────────────┘ │
│ NORMAL  hjkl move · Enter select · e2e4 type · Tab chat · : command │
└─────────────────────────────────────────────────────────────────────┘
```

---

## Features

- **Score-based matchmaking** — Elo-proximity pairing whose tolerance widens while you wait
  (±100 at 0 s → ±800 at 70 s), so even a small server finds you a game.
- **Friend rooms** — generate a 6-character code, share it, play unrated by default.
- **Authoritative rules** — the Go engine validates every move; castling, en passant, promotion,
  check, checkmate, stalemate, 50-move and threefold repetition are all server-enforced.
- **Live in-match chat** — mediated per match, isolated to the two players, sequenced and
  rate-limited server-side.
- **Terminal-first controls** — Vim `hjkl` navigation, arrow keys, direct algebraic input
  (`e2e4`, `O-O`, `e7e8q`, `Nf3`), and a `:` command palette.
- **Live clocks & ratings** — Fischer increment, server-authoritative timeouts, Elo with K-factor
  tiers.
- **Resilience** — 30-second reconnect window with chat backfill, explicit resignation and
  abandonment penalties.
- **Works out of the box** — the released binary bakes in the hosted server URL. One command, no
  config. Point it anywhere else with `--server` or `TERMCHESS_SERVER` for self-hosted play.

---

## Installation

Pick whichever channel you already use.

### `cargo install` (from crates.io)

```bash
cargo install termchess
```

### Homebrew (macOS / Linux)

```bash
brew tap termchess/tap
brew install termchess
```

### Arch Linux (AUR)

```bash
yay -S termchess-bin        # or: paru -S termchess-bin
```

### Nix (flake)

```bash
nix run github:termchess/chess          # run without installing
nix profile install github:termchess/chess
```

### Universal installer (`curl | sh`)

```bash
curl -fsSL https://github.com/termchess/chess/releases/latest/download/termchess-installer.sh | sh
```

Installs to `${TERMCHESS_INSTALL_DIR:-$HOME/.local/bin}` after verifying the published checksum.

### Windows

```powershell
powershell -c "irm https://github.com/termchess/chess/releases/latest/download/termchess-installer.ps1 | iex"
```

Windows Terminal is recommended; if glyphs misrender, run `termchess --ascii`.

### From source

```bash
git clone https://github.com/termchess/chess && cd chess/project
make build
./client/target/release/termchess --version
```

Requires Go ≥ 1.23 and Rust ≥ 1.82.

---

## Quickstart

### Play on the hosted server (zero config)

```bash
termchess
```

The released binary connects to `wss://termchess.fly.dev/ws`. Pick a username, hit **Quick match**,
and you are playing. Two people on two machines is enough — the server pairs you by rating.

### Run the server locally

```bash
# terminal 1 — server
cd project
make dev                      # or: ./bin/chessd --addr 127.0.0.1:8080

# terminal 2 and 3 — clients pointed at your server
TERMCHESS_SERVER=ws://127.0.0.1:8080/ws termchess
TERMCHESS_SERVER=ws://127.0.0.1:8080/ws termchess --username bob
```

Or build a client whose *default* is your server:

```bash
cd project/client
TERMCHESS_DEFAULT_SERVER_URL=ws://192.168.1.20:8080/ws cargo build --release
```

URL resolution order: `--server` → `TERMCHESS_SERVER` → baked `DEFAULT_SERVER_URL` →
`ws://127.0.0.1:8080/ws`. Run `termchess --show-config` to see what is in effect and why.

### Play a friend

1. Client A: `c` in the lobby → share the 6-character code.
2. Client B: type the code under **Join room** → `j`.

### Chat and finish

`Tab` focuses chat. `:` opens the palette: `:resign`, `:draw`, `:flip`, `:ascii`, `:help`.

---

## Architecture

```
┌─────────────────────────┐        ┌─────────────────────────┐
│  termchess (Rust)       │        │  termchess (Rust)       │
│  ratatui · crossterm    │        │  ratatui · crossterm    │
│  TEA state loop         │        │  TEA state loop         │
│  tokio WS task          │        │  tokio WS task          │
└───────────┬─────────────┘        └───────────┬─────────────┘
            │  JSON v1 over WebSocket (wss)    │
            └───────────────┬──────────────────┘
                            ▼
        ┌───────────────────────────────────────────────┐
        │  chessd (Go 1.23, authoritative)              │
        │                                               │
        │  transport/ws   session pumps · auth · rate   │
        │        │                                      │
        │  GameManager    matches · queues · rooms      │
        │     │       │                                 │
        │  Matchmaking │  Match (ChatMediator)          │
        │  Strategy    │   turn deque · clocks · chat   │
        │     │        │        │                       │
        │  SQLite store│   chess.StandardRules          │
        └───────────────────────────────────────────────┘
                     │
              /data/chess.db (volume)
```

### Design patterns (preserved from the reference LLD)

| Pattern | Role | Location |
|---|---|---|
| **Singleton / Orchestrator** | One `GameManager` per process owns matches, queues, rooms, counter | `server/internal/match/manager.go` |
| **Strategy** | `MatchingStrategy`; `ScoreBasedMatching` (default) + `FriendCodeMatching` | `server/internal/matchmaking/` |
| **Mediator** | `Match` is the `ChatMediator`; `Session` is a `Colleague`; the manager never routes chat | `server/internal/match/mediator.go` |
| **Factory** | `NewPiece(type, color)` validates and constructs all six piece kinds | `server/internal/chess/piece_factory.go` |
| **Turn deque** | `[White, Black]`, front is to move, rotate per ply | `server/internal/match/match.go` |
| **TEA (Elm)** | `Model` / `Message` / `update` / `view` with pure reducers | `client/src/update.rs` |

The engine package is **pure**: no IO, no goroutines, no wall-clock reads — which is what makes
perft, fuzzing, and property tests possible.

### Wire protocol

Versioned JSON envelopes over WebSocket text frames:

```json
{ "v": 1, "id": "c-17", "type": "make_move",
  "payload": { "match_id": "m_01J8Z3", "from": "e2", "to": "e4" } }
```

Client messages: `auth`, `queue_join`, `create_friend_room`, `join_friend_room`, `make_move`,
`send_chat`, `resign` (+ `queue_leave`, `resume_match`, `request_draw`, `ping`).

Server events: `auth_ok`, `queue_status`, `match_found`, `board_state_sync`, `chat_broadcast`,
`game_over`, `error` (+ friend-room, draw, disconnect events).

Full contract: [`docs/plans/00-architecture-and-protocol.md`](docs/plans/00-architecture-and-protocol.md).

---

## Keybindings

### Global

| Key | Action |
|---|---|
| `?` | Help overlay |
| `Ctrl-C` | Quit (restores terminal) |
| `Tab` / `Shift-Tab` | Cycle focus / form fields |
| `Esc` | Cancel mode or selection |

### Lobby

| Key | Action |
|---|---|
| `Enter` | Quick match / submit focused field |
| `c` | Create friend room |
| `j` | Join friend room |
| `y` | Toggle rated |
| `t` | Cycle time control (10+0 → 5+3 → 3+2) |
| `q` | Quit |

### Board (Normal mode)

| Key | Action |
|---|---|
| `h` `j` `k` `l` / arrows | Move cursor |
| `H` `J` `K` `L` | Jump 4 squares |
| `Enter` / `Space` | Select piece, then move to target |
| `i` or any piece letter | Start algebraic input |
| `f` | Flip board |
| `Tab` | Focus chat |
| `:` | Command palette |
| `q` | Leave match (confirm to resign) |
| `PageUp` / `PageDown` | Scroll move history |

### Algebraic input

| Input | Meaning |
|---|---|
| `e2e4` | UCI move |
| `e2-e4`, `e2 e4` | Accepted separators |
| `O-O`, `O-O-O`, `0-0` | Castling |
| `e7e8q` | Promotion (`r`, `b`, `n` also valid) |
| `Nf3`, `Bxc6`, `Qxf7#` | SAN, resolved against legal moves |
| `Esc` | Cancel input |

### Chat

| Key | Action |
|---|---|
| `Tab` | Enter composer / return to board |
| `Enter` | Send |
| `PageUp` / `PageDown` | Scroll (pauses auto-scroll) |
| `Esc` | Leave composer |

### Commands (`:`)

`:resign` · `:quit` · `:draw` · `:flip` · `:ascii` · `:help` · `:reconnect` · `:debug`

---

## Self-hosting & deployment

### Docker

```bash
docker build -t termchess-server .
docker run -d --name termchess -p 8080:8080 \
  -v termchess-data:/data \
  -e TERMCHESS_ENV=prod \
  -e TERMCHESS_AUTH_SECRET="$(openssl rand -hex 32)" \
  termchess-server
curl -sf localhost:8080/healthz
```

### Fly.io (Mumbai `bom`)

```bash
fly launch --config deploy/fly/fly.toml --no-deploy
fly volumes create chess_data --region bom --size 1
fly secrets set TERMCHESS_AUTH_SECRET="$(openssl rand -hex 32)"
fly deploy --config deploy/fly/fly.toml
bash deploy/smoke/smoke.sh https://<your-app>.fly.dev
```

Fly terminates TLS, so clients connect with `wss://`. The config keeps exactly one always-on
machine: live matches and the SQLite writer live in that process. Railway config is provided in
`deploy/railway/railway.json` (also pinned to one replica).

Complete runbooks — image design, region rationale, backups, rollback, certificate and secret
rotation — are in [`docs/plans/05-deployment-and-distribution.md`](docs/plans/05-deployment-and-distribution.md).

---

## Development

```bash
make fmt        # gofmt + cargo fmt
make lint       # go vet + golangci-lint + clippy -D warnings
make test       # go test -race ./... + cargo test
make build      # bin/chessd + client/target/release/termchess
make e2e        # integration suite with a real server
make dev        # run the server in the foreground
make ci         # fmt + lint + test + build (what CI runs)
```

### Engine tests

```bash
cd server
go test ./internal/chess -run 'TestScholarsMate|TestPerft' -v
go test ./internal/chess -bench . -benchmem
```

---

## Repository layout

```
project/                    ← this repository
├── README.md
├── Dockerfile  dist-workspace.toml  flake.nix  Makefile
├── protocol/               # versioned wire contract + fixtures
├── server/                 # Go: chessd, engine, match, matchmaking, ws, store
├── client/                 # Rust: termchess (ratatui + tokio)
├── deploy/                 # fly.toml, railway.json, smoke tests
├── docs/plans/             # mirrored design docs (00–05)
└── .github/workflows/      # ci.yml, release.yml, publish.yml
```

The design-of-record lives in a separate planning folder outside this repository and is mirrored
into `docs/plans/` at each milestone.

---

## Roadmap

| Milestone | Scope | Tickets |
|---|---|---|
| **M1** Foundations | Monorepo, protocol, Go bootstrap | 01–03 |
| **M2** Engine | Board, movegen, rules, SAN | 04–06 |
| **M3** Server | Match domain, SQLite, GameManager, matchmaking, mediator, WebSocket | 07–10 |
| **M4** TUI | TEA shell, lobby, board, input, chat, CLI | 11–14 |
| **M5** Integration | E2E, reconnection, hardening, polish | 15–16 |
| **M6** Deployment | Docker/Fly/Railway, cargo-dist, package managers, SSH gateway | 17–20 |

Full ticket list with acceptance criteria and verification commands:
[`docs/plans/04-tickets-and-milestones.md`](docs/plans/04-tickets-and-milestones.md).

Post-1.0: Chess960, PGN import/export, Stockfish bot opponents, tournaments, spectator mode, web
client on the same protocol, Postgres-backed multi-region deployment.

---

## Contributing

1. Read `docs/plans/00` → `docs/plans/05` before writing code.
2. One ticket per branch, **exactly one Conventional Commit** per ticket — see the mandatory rules
   in [`docs/plans/04`](docs/plans/04-tickets-and-milestones.md#2-mandatory-git--execution-rules).
3. `make ci` must pass before every commit.
4. Keep modules domain-focused (`board.go`, `rules.go`, `match.go`, `ui/board.rs`, `net/ws.rs`).
5. Never commit secrets, `*.db`, `target/`, `bin/`, or release archives.

---

## License

MIT — see [`LICENSE`](LICENSE).
