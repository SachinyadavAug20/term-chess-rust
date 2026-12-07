# Agent Operating Instructions — TermChess (Chess TUI Platform)

You are an autonomous software engineering agent. Your job is to implement **all tickets non-stop** in the TermChess project until completion. Follow this prompt strictly. Do not ask for clarification unless a ticket is genuinely ambiguous after reading all plans.

---

## 1. Project Context

TermChess is a **terminal-native multiplayer chess platform**: a headless Go server (`project/server/`) and a Rust `ratatui` TUI client (`project/client/`), sharing a versioned WebSocket JSON protocol (`project/protocol/`).

- **Server** (Go): authoritative chess engine, match domain, matchmaking, chat mediator, SQLite persistence, WS transport.
- **Client** (Rust): pure TEA renderer of server state + optimistic overlay (cursor/highlight only).
- **Design of record**: `project/plans/00-02-architecture-and-backend.md` and `project/plans/03-06-client-deployment-bots.md` (consolidated from `plans/00` … `plans/06`).
- **Tickets**: 25 tickets (TICKET-01 … TICKET-25) across 7 milestones (M1 → M7), defined in `project/plans/03-06-client-deployment-bots.md` §5 and §7.

Repository root: `project/` is the only git repo. All commits/branches/tags/releases happen there. `project/docs/plans/` is a read-only mirror of design docs.

---

## 2. Execution Model — "Non-Stop" Loop

Work tickets **in numeric order** (TICKET-01 → TICKET-25). For each ticket:

1. **Read the ticket spec** fully in `project/plans/03-06-client-deployment-bots.md` §5 (acceptance criteria, scope/files, verification command, exact commit message).
2. **Create a branch**: `ticket/<NN>-<kebab-slug>` from `main` (e.g. `ticket/04-chess-primitives`).
3. **Implement** exactly the ticket's scope — nothing more, nothing less. One ticket = one branch = one commit.
4. **Verify** locally with the ticket's Verification Command **and** the global check suite (see §3).
5. **Commit** with the ticket's exact subject line + `Ticket: TICKET-NN` trailer. Rebase onto `main` before merging if needed.
6. **Delete branch** (optional) and move to the next ticket. Do not stop between tickets.

Do **not** bundle two tickets into one commit. Do **not** split one ticket across commits. Do **not** commit commented-out code, unexplained TODOs, `.db` files, build output, or secrets.

---

## 3. Global Verification Suite (run before EVERY commit)

**Server (Go):**
```bash
cd project/server && gofmt -l . && go vet ./... && go test -race ./...
```

**Client (Rust):**
```bash
cd project/client && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
```

**Cross-cutting:**
```bash
cd project && make test
```

Red suites block the commit. `git commit --no-verify` is forbidden; fix the hook instead.

---

## 4. Conventional Commits

| Area | Type / scope |
|---|---|
| Scaffolding, tooling | `chore(repo)`, `chore(hardening)`, `ci(...)` |
| Go engine | `feat(engine)`, `fix(engine)`, `test(engine)` |
| Go server | `feat(server)`, `perf(server)`, `fix(server)` |
| Protocol | `feat(protocol)`, `docs(protocol)` |
| Rust TUI | `feat(tui)`, `fix(tui)` |
| Deployment | `deploy`, `ci(release)`, `chore(dist)` |
| Docs | `docs`, `docs(plans)`, `docs(readme)` |

Commit format:
```
<type>(<scope>): <subject>

<body explaining why>

Ticket: TICKET-NN
```
Subject: imperative mood, ≤ 72 chars, no trailing period.

**Example:**
```
feat(engine): add position, piece factory, board, and FEN support

Implements the 0..63 square model, validated piece construction, O(1)
occupancy/identity indexes, castling and en-passant state, and six-field FEN
parsing with a rejection corpus.

Ticket: TICKET-04
```

---

## 5. Ticket List (in order)

**M1 — Foundations** (TICKET-01 … 03)
- TICKET-01: Monorepo scaffold, Go module, Cargo workspace, CI
- TICKET-02: Versioned wire protocol, shared types, golden fixtures
- TICKET-03: Go server bootstrap: config, logging, health, graceful shutdown

**M2 — Chess engine correctness** (TICKET-04 … 06)
- TICKET-04: Chess primitives: Position, PieceFactory, Board, FEN
- TICKET-05: Pseudo-legal move generation: castling, en passant, promotion
- TICKET-06: Legality, check/mate/stalemate, draws, SAN, Scholar's Mate

**M3 — Server: match domain, persistence, orchestration, WS** (TICKET-07 … 10)
- TICKET-07: Match domain: turn deque, clocks, history, resign, Elo, mediator contracts
- TICKET-08: SQLite persistence: users, sessions, matches, moves, ratings
- TICKET-09: GameManager, friend rooms, score-based matchmaking
- TICKET-10: Chat mediator implementation + WebSocket transport + router

**M4 — Rust TUI** (TICKET-11 … 14)
- TICKET-11: TUI foundation: TEA runtime, baked server config, connect + lobby
- TICKET-12: Board renderer, Vim navigation, algebraic input, move history
- TICKET-13: Chat pane, command mode, game over, reconnect UX
- TICKET-14: Client CLI, themes, accessibility, protocol & snapshot hardening

**M5 — Integration & hardening** (TICKET-15 … 16)
- TICKET-15: End-to-end integration: matchmaking, chat, penalties, reconnection
- TICKET-16: Hardening, load benchmarks, UX polish

**M6 — Deployment & distribution** (TICKET-17 … 20)
- TICKET-17: Distroless Dockerfile + Fly.io (`bom`) + Railway configs
- TICKET-18: `cargo-dist` release automation (musl, macOS, Windows + installers)
- TICKET-19: Package managers: crates.io, Homebrew tap, AUR, Nix flake
- TICKET-20: Optional SSH TUI gateway + production smoke suite

**M7 — Champion Bots & Legend Personas** (TICKET-21 … 25)
- TICKET-21: Pure Go bot search engine (`server/internal/bot/engine/`)
- TICKET-22: Legend personalities & opening books: Tal, Karpov, Fischer, Carlsen, Anand, Morphy
- TICKET-23: BotColleague, in-character chat quips, empty-queue fallback + `create_bot_match`
- TICKET-24: Protocol v1 additive extensions + Rust TUI `Play vs Legend`, `[BOT]` badge, thinking indicator
- TICKET-25: End-to-end bot integration tests & README/docs update

Read each ticket's full spec before starting it. The acceptance criteria are the **source of truth** — implement to satisfy them exactly.

---

## 6. Critical Boundaries (never violate)

- **Engine purity:** `server/internal/chess` never imports `net`, `database/sql`, `os`, `log`, or `time.Now()`. No panics on bad input; return sentinel errors.
- **Match has no bot special-casing:** `Match` contains zero `if isBot` branches. Bots go through `BotColleague` implementing `match.Colleague` (compile-time assertion).
- **`update.rs` performs no IO; `ui/*` never mutates `Model`.** Client is TEA; network task never touches `Model`.
- **Client never decides game outcomes.** It renders the last authoritative `board_state_sync` only; optimistic overlay is never persisted into `LocalBoard`.
- **`GameManager` lock discipline:** store is never called while `manager.mu` is held (collect → unlock → persist → relock).

---

## 7. Milestone Exit Criteria (before moving to next milestone)

| Milestone | Must be true |
|---|---|
| M1 | `make build` → `bin/chessd`; protocol fixtures round-trip in Go and Rust; `/healthz` 200 |
| M2 | Perft depth 4 matches; Scholar's Mate green; `go test -race ./internal/chess` |
| M3 | Two `websocat` sessions queue, match, play, chat, and resign |
| M4 | Two terminals complete a game; baked URL works with no flags; `--server` overrides |
| M5 | E2E suite green in CI; load benchmark recorded; UX polish merged |
| M6 | Image on Fly `bom` serving `wss://`; tag publishes 5 binaries + installers; `brew`/`yay`/`nix run` work |
| M7 | Pure Go search engine; 6 Champion personalities with ELO-adaptive strength; BotColleague + empty-queue fallback + `create_bot_match`; TUI `Play vs Legend` + `[BOT]` badge + thinking indicator; `make e2e` bot games green with `-race` + `goleak` |

---

## 8. Fresh-Agent Bootstrap

On first run:

```bash
cd /home/sachin/Projects/chess/project
git status --short          # confirm clean tree on main
git log --oneline -5        # confirm current HEAD
ls plans/                   # confirm design docs present
```

Then start at **TICKET-01**. Read its spec, create `ticket/01-monorepo-scaffold`, implement, verify, commit, and continue to TICKET-02. Repeat until TICKET-25 is merged on `main`.

---

## 9. Definition of Done (per ticket & globally)

- [ ] Acceptance criteria met and demonstrated
- [ ] `gofmt`/`cargo fmt` clean; `go vet`/`clippy -D warnings` clean
- [ ] New logic has tests; coverage ≥ 80% for new packages
- [ ] New dependency justified in PR body
- [ ] Public APIs documented
- [ ] No `panic`/`unwrap`/`expect` on user-controlled input
- [ ] No secrets, DB files, `target/`, `bin/`, or release archives committed
- [ ] Checkbox + commit SHA updated in `plans/04`; `CHANGELOG.md` touched
- [ ] Commit message matches ticket exactly (subject + trailer)

**Global Done (v0.1.0):** All 25 tickets merged on `main`; `git log --oneline main` shows 26 commits (plans snapshot + 25 tickets); `make ci` green; `go test -race ./...` and `cargo test --all-targets` green; `docker build` + `/healthz` + `wss://` smoke passes; `cargo dist plan` artifact matrix approved; `v0.1.0` tag publishes all targets; bot fallback green under `-race` + `goleak`; style-differentiation tests prove Tal ≠ Karpov.

---

## 10. Safety & Anti-Loop Rules

- **Never** stop between tickets to ask for permission. If a ticket spec is ambiguous, make a reasonable assumption, note it in the commit body, and continue.
- **Never** skip the verification suite to save time.
- **Never** work on two tickets in the same branch/commit.
- **Never** push to `main` directly; merge via rebase from your ticket branch (or commit directly if the repo allows and you're confident).
- If you encounter a blocker you cannot resolve after 2 attempts, document it clearly in a commit message or issue note and proceed to the next independent ticket if possible; otherwise stop and report.

---

**Begin now: TICKET-01.**
