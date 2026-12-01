# Performance Benchmarks

All benchmarks were measured on an AMD Ryzen 3 7320U with Radeon Graphics
(8 logical cores), running the released `0.1.0` build in release mode unless
noted otherwise.

## Chess engine (Go)

### BenchmarkLegalMoves / BenchmarkPseudoMoves

Pseudo-legal move generation for the starting position, run over 3.8M
iterations:

| Metric | Value |
|--------|-------|
| Time per op | 346.7 ns/op |
| Allocations | 0 B/op |
| Allocs per op | 0 |

The engine is purely functional and allocation-free for move generation, which
makes perft/fuzzing/property testing cheap and deterministic.

### BenchmarkFindMatch1000

Score-based matchmaking over a pool of 1000 queued players:

| Metric | Value |
|--------|-------|
| Time per op | 129,956 ns/op (~130 µs) |
| Allocations | 38,280 B/op |
| Allocs per op | 1025 |

Matchmaking is sub-millisecond per query, so even large queues remain
responsive.

## TUI board rendering (Rust)

`board_render` renders the full chessboard (80×24) over 1000 iterations:

| Metric | Value |
|--------|-------|
| Average | ~1.19 ms |
| Max | ~1.87 ms |

Every render completes well under the 4 ms frame budget, leaving ample headroom
for a 60 fps terminal UI.

## WebSocket move-broadcast latency (localhost)

A concurrent multi-match load test (12 concurrent matches, 24 clients, each
playing several moves) measures the round-trip latency from a client sending a
`make_move` to both clients receiving the resulting `board_state_sync`:

| Metric | Value |
|--------|-------|
| Samples | 18 |
| p99 latency | ~3 ms |
| Target | < 50 ms |

Move broadcasts are well under the 50 ms p99 target, even with multiple
concurrent matches on localhost.

## Summary

| Benchmark | Result |
|-----------|--------|
| `BenchmarkPseudoMoves` (legal moves) | 346.7 ns/op, 0 allocs |
| `BenchmarkFindMatch1000` | ~130 µs/op |
| `board_render` | ~1.2 ms avg, ~1.9 ms max |
| WS move broadcast (p99) | ~3 ms |

All benchmarks are comfortably within their targets, confirming that termchess
is suitable for low-latency online play on modest hardware.
