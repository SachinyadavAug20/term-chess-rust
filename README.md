<p align="center">
  <img src="docs/assets/logo.svg" alt="termchess" width="80" height="80" />
</p>

<h1 align="center">termchess</h1>

<p align="center"><strong>Keyboard-first terminal chess — offline, solid, and instant.</strong></p>

<p align="center"><em>Ratatui TUI · Authoritative chess rules (shakmaty) · Negamax engine with Softmax
difficulties · Pass & Play · No WebSocket, no browser, no Electron</em></p>

<p align="center">
  <a href="https://www.rust-lang.org"><img src="https://img.shields.io/badge/Rust-000000?style=flat-square&logo=rust&logoColor=white" alt="Rust" /></a>
  <a href="https://ratatui.rs"><img src="https://img.shields.io/badge/Ratatui-FF6B6B?style=flat-square" alt="Ratatui" /></a>
</p>

<hr />

<p align="center"><strong>TERMCHESS — TERMINAL CHESS, BUILT IN RUST</strong></p>

<p align="center">RUST · RATATUI · TERMINAL-FIRST · OFFLINE-FIRST</p>

<p align="center">
  <a href="https://github.com/termchess/chess"><strong>GitHub</strong></a> ·
  Terminal-first · No browser · No Electron · No network required
</p>

<hr />

---

## Features

- **16×16 4-tone HD pixel-art pieces** — crisp block-art sprites for Kings, Queens, Rooks, Bishops, Knights and Pawns, with automatic half-block / Unicode / ASCII fallbacks for any terminal (Kitty, Ghostty, WezTerm, iTerm2, Sixel).
- **Keyboard-first UX** — Neovim-style Jump Labels (`Space`), direct SAN typing with ghost preview (`Nf3`, `O-O`, `exd5`), tactical X-Ray (`x`), Coach Whisper on Undo (`u`), premove queue, and a built-in Unix-style manual (`?`).
- **Built-in engine** — Negamax with alpha-beta pruning and quiescence search, human-like Softmax difficulties from `Easy ~700` to `Master ~2000`. Full FIDE rules (castling, en passant, promotion, checkmate, stalemate, 50-move, threefold, insufficient material).
- **Pass & Play** — local two-player chess on one terminal.
- **Optional external UCI engine** — `--engine` for Stockfish-compatible opponents.
- **Clean formal TUI** — centered menu card with solid selection bars, inverted match-setup pills, and a contextual hint strip. Solid colors only: no gradients, no blur, no emojis.

---

## Installation

### From source

```bash
git clone https://github.com/termchess/chess && cd chess/project
make build
./client/target/release/termchess --version
```

Requires Go ≥ 1.23 (server) and Rust ≥ 1.82 (client).

### Cargo

```bash
cargo build --release          # in project/client
./target/release/termchess
```

---

## Quickstart

### Play offline (zero config)

```bash
./client/target/release/termchess
```

The app boots straight into the offline Main Menu — no WebSocket is ever dialed on startup. Pick `Easy`, `Medium`, `Hard`, `Master`, or `Pass & Play`, then hit `Enter`.

### Controls

| Key | Action |
|-----|--------|
| `j` / `k` | Move selection up / down (wraps) |
| `1`–`5` | Jump to opponent row |
| `6` | Open the manual |
| `h` / `l` | Toggle side (White / Random / Black) |
| `t` | Cycle clock (5+0 / 10+0 / 3+2 / Off) |
| `v` | Cycle board art (hd / pixel / unicode) |
| `s` | Cycle board skin |
| `Enter` | Start the selected match |
| `q` / `Esc` | Quit |

### In-match

| Key | Action |
|-----|--------|
| `h` `j` `k` `l` / arrows | Move cursor |
| `Enter` / `Space` | Select piece, then move to target |
| `i` / piece letter | Start direct SAN input (`Nf3`, `O-O`, `exd5`) |
| `Space` | Jump labels |
| `x` | Tactical X-Ray |
| `u` | Undo (coach whisper) |
| `v` / `s` | Cycle board art / skin |
| `f` | Flip board |
| `?` | Manual |
| `^R` | Resign |
| `q` | Quit |

---

## Architecture

termchess is a pure TEA (Elm) Rust client: `Model` / `Message` / `update` / `view`, with `update.rs` performing no IO and `ui/*` never mutating `Model`. Chess rules are enforced by `shakmaty`; the built-in engine is a Negamax/alpha-beta/quiescence search with Softmax difficulty scaling.

---

## Development

```bash
make fmt        # cargo fmt
make lint       # cargo clippy --all-targets -D warnings
make test       # cargo test
make build      # client/target/release/termchess (+ bin/chessd)
make ci         # fmt + lint + test + build
```

---

## Roadmap

Online Multiplayer — coming soon. (The `Online` menu item reads the note but never opens a connect screen.)

---

## License

MIT — see [`LICENSE`](LICENSE).
