<div align="center">
  <img src="https://raw.githubusercontent.com/SachinyadavAug20/term-chess-rust/main/docs/assets/logo.svg" width="84" height="84" alt="termchess" />
  <h1>termchess</h1>
  <p><strong>Keyboard-first offline terminal chess in pure Rust.</strong></p>
  <p><em>16×16 Pixel Art · Home-Row Jump Labels · Direct SAN Typing · Built-in Alpha-Beta Engine</em></p>
  <p>
    <img src="https://img.shields.io/badge/Rust-1.85+-000000?style=flat-square&logo=rust&logoColor=white" alt="Rust" />
    <img src="https://img.shields.io/badge/Ratatui-TUI-F59E0B?style=flat-square" alt="Ratatui" />
    <img src="https://img.shields.io/badge/Rules-FIDE%20(shakmaty)-1F2937?style=flat-square" alt="FIDE Rules" />
    <img src="https://img.shields.io/badge/Graphics-Kitty%20%2B%20Text%20Fallback-11141B?style=flat-square" alt="Kitty Graphics" />
  </p>
</div>

<hr />

<div align="center">
  <p><strong>TERMCHESS — KEYBOARD-DRIVEN OFFLINE CHESS, BUILT IN RUST</strong></p>
  <p>RUST · RATATUI · SHAKMATY · ALPHA-BETA ENGINE · KITTY GRAPHICS PROTOCOL</p>
  <p>
    <a href="https://crates.io/crates/termchess"><strong>crates.io</strong></a> ·
    <a href="https://github.com/SachinyadavAug20/term-chess-rust/releases/tag/v0.1.1">v0.1.1 Release</a> ·
    <a href="LICENSE">MIT License</a>
  </p>
</div>

<hr />

## Overview

termchess is a fast, offline-first terminal chess client written in pure Rust. It boots straight into a local terminal interface with zero browser or network overhead, pairing 16×16 pixel-art pieces with keyboard-first controls.

It enforces full FIDE rules via `shakmaty`, runs a non-blocking Negamax/Alpha-Beta/Quiescence engine across four Softmax difficulty tiers (`Easy ~700` to `Master ~2000`), supports local two-player `Pass & Play`, and optionally connects to an external UCI engine (`--engine`).

## Features

Home-row jump labels (`Space` / `;`) — two-keystroke piece selection and destination jumps without touching arrow keys or a mouse.

Direct SAN input with ghost preview — type standard algebraic moves (`e4`, `Nf3`, `exd5`, `O-O`, `e8=Q`) with live square previews before confirming.

Tactical X-Ray (`x`) — overlays square control balance and flags undefended pieces on the board.

Undo with coach whisper (`u`) — rewinds your last turn and displays a one-line engine evaluation tip.

Premove queueing — queue your next move while the engine thinks for instant execution.

16×16 pixel-art rendering — sharp Kitty graphics protocol sprites (Kitty, Ghostty, WezTerm, iTerm2) with automatic `pixel`, `unicode`, and `ascii` fallbacks (`v` / `--pieces`) and four board themes (`s`).

Saved preferences & built-in guide — persists board art, skin, clock, and difficulty in `~/.config/termchess/prefs.toml`, with an in-app quick guide (`?`).

## Tech Stack

| Layer | Tools |
| --- | --- |
| Language | Rust (2021 edition) |
| Terminal UI | Ratatui, Crossterm |
| Chess Rules | `shakmaty` (FIDE legal move generation, Zobrist repetition, 50-move rule) |
| Engine | Built-in Negamax + Alpha-Beta + Quiescence search (Softmax tiers), optional external UCI |
| Rendering | Kitty Graphics Protocol (16×16 RGBA sprites), Unicode half-block & ASCII fallbacks |
| Distribution | crates.io, GitHub Releases (x86_64 Linux), POSIX `install.sh` |

## Getting Started

### 1. Cargo (`crates.io`)

```bash
cargo install termchess
```

### 2. Quick Install Script (Linux x86_64)

```bash
curl -fsSL https://raw.githubusercontent.com/SachinyadavAug20/term-chess-rust/main/install.sh | sh
```

### 3. Prebuilt Release Binary (`v0.1.1`)

```bash
curl -LO https://github.com/SachinyadavAug20/term-chess-rust/releases/download/v0.1.1/termchess-v0.1.1-x86_64-unknown-linux-gnu.tar.gz
curl -LO https://github.com/SachinyadavAug20/term-chess-rust/releases/download/v0.1.1/SHA256SUMS.txt
sha256sum -c SHA256SUMS.txt
tar -xzf termchess-v0.1.1-x86_64-unknown-linux-gnu.tar.gz
./termchess-v0.1.1-x86_64-unknown-linux-gnu/termchess
```

### 4. Build from Source

```bash
git clone https://github.com/SachinyadavAug20/term-chess-rust.git
cd term-chess-rust/client
cargo build --release
./target/release/termchess
```

## Controls

| Key | Action |
| --- | --- |
| `Space` / `;` | Open home-row jump labels (piece → destination) |
| `e4`, `Nf3`, `O-O` | Type SAN move directly with ghost preview |
| `Arrows` + `Enter` | Move cursor and select square |
| `x` | Toggle tactical X-Ray (square control & hanging pieces) |
| `u` | Undo last turn and show a one-line coach tip |
| `v` / `s` / `f` | Cycle piece style / Cycle board skin / Flip board |
| `g` | Star `SachinyadavAug20/term-chess-rust` on GitHub |
| `?` / `Ctrl+R` / `q` | Open quick guide / Resign match / Quit |

## CLI Options

```bash
termchess [--pieces hd|pixel|unicode|ascii] [--engine PATH] [--version] [--help]
```

| Flag | Description |
| --- | --- |
| `--pieces` | Piece render mode: `hd`, `pixel`, `unicode`, `ascii` |
| `--engine` | Path to an external UCI engine for engine matches |
| `--version` | Print version and exit |
| `--help` | Print usage information and exit |

## Project Structure

```
client/
├── src/
│   ├── chess/      Board state, FIDE rules, SAN parser, Alpha-Beta & UCI engine
│   ├── ui/         Main menu, 16×16 HD sprites, pure-text board, manual, status bar
│   ├── app.rs      Terminal lifecycle and event loop
│   ├── config.rs   CLI flags and ~/.config/termchess/prefs.toml persistence
│   ├── model.rs    Application state
│   └── update.rs   Keyboard, mouse, clock, and engine message handling
└── tests/          Integration and TestBackend UI regression tests
docs/assets/        Logo SVG
install.sh          POSIX one-command Linux installer
```

## Roadmap

v0.1.1 is offline-first; online multiplayer (matchmaking and friend rooms) is planned for a future release.

## License

MIT — see `LICENSE`.
