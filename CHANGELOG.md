# Changelog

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
