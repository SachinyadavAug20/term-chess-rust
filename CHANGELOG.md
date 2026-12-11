# Changelog

## [0.1.1] - 2026-12-11

### Released

- Add in-TUI "Star Repo" option (`g` / `Star Repo` row): stars `SachinyadavAug20/term-chess-rust` via `gh api` when available, falls back to opening the repo URL in the default browser, and shows the repo URL if both fail. Persists `starred = true` in `~/.config/termchess/prefs.toml`.
- Add transient `lobby_notice` message shown in the lobby hint strip after starring (cleared on nav).
- Update lobby footer: wide terminals (>= 96 cols) show `g star`; narrow terminals drop `v art` and `g star` to avoid clipping.
- Bump version to `0.1.1` across crate, lockfile, and release artifacts.

## [0.1.0] - 2026-12-11

### Released

- Redesign the Main Menu as a formal TUI: centered card (max 56 cols), crisp block wordmark header (auto-hides below 28 rows so 80×24 stays clean), grouped PLAY/MORE/MATCH SETUP sections with hairline headers, full-row solid selection bars, solid inverted pills (Side / Clock / Board art), and a one-line contextual hint strip.
- Fix MATCH SETUP pill alignment: labels and pills now share the exact same row; right-aligned ELO column never shifts when the selection bar moves; top-right `╮` corner stays intact.
- Fix the Match footer: always `offline` offline (never `online`/`disconnected`), bracket-free amber keycaps, zero clipping at 80×24, 96×36, 140×48.
- Restore `8..1` rank coordinates on both edges of the HD board.
- Clean game-over UI: emerald/crimson/gold-bordered result cards (`YOU WIN` / `YOU LOST` / `DRAW` / `WHITE WINS` / `BLACK WINS`), crowned/dimmed player cards, board border accent, crimson mated-King highlight, yellow cursor hidden on game over.
- Persist user preferences (skin, pieces, clock, difficulty, side) to `~/.config/termchess/prefs.toml` (overridable via `TERMCHESS_PREFS_PATH`).
- Add regression tests for all four visual bugs plus preference persistence.
- Polish README/CHANGELOG for the shipped v0.1.0 app.

## 0.1.0

### M1 — Foundations

- TICKET-01: scaffold monorepo, Go server module, Rust client workspace, CI
- TICKET-02: versioned wire schema and Go/Rust protocol bindings
- TICKET-03: bootstrap chessd with config, logging, and health endpoints

### M2 — Chess engine

- TICKET-04: add position, piece factory, board, and FEN support
- TICKET-05: generate pseudo-legal moves including castling, en passant, and promotion
- TICKET-06: enforce legal moves with check, mate, stalemate, and SAN

### M3 — Server

- TICKET-07: add match lifecycle, turn deque, clocks, Elo, and mediator contracts
- TICKET-08: add SQLite persistence for users, matches, moves, and ratings
- TICKET-09: implement GameManager, friend rooms, and score-based matchmaking
- TICKET-10: implement score-based matching and friend-room strategies
- TICKET-11: implement chat mediator and WebSocket session transport

### M4 — TUI

- TICKET-11: add TEA runtime, baked server config, and lobby screen
- TICKET-12: render chessboard with Vim and algebraic move input
- TICKET-13: add chat pane, command mode, and reconnect handling
- TICKET-14: complete chat pane, command palette, resign confirm, and reconnect UX

### M5 — Integration

- TICKET-15: add end-to-end integration harness for matchmaking, moves, chat, penalties, and reconnection
- TICKET-16: record benchmarks (docs/perf.md), finalize CHANGELOG, and polish release
