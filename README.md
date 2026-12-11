<p align="center">
  <img src="docs/assets/logo.svg" width="84" alt="termchess" />
</p>

<h1 align="center">termchess</h1>

<p align="center">Keyboard-first offline terminal chess written in pure Rust.</p>

<p align="center">
  <a href="https://github.com/SachinyadavAug20/term-chess-rust/releases/tag/v0.1.0">v0.1.0</a> &
  <a href="LICENSE">MIT License</a> &
  <a href="https://www.rust-lang.org">Rust</a> &
  <a href="https://github.com/SachinyadavAug20/term-chess-rust/releases">Releases</a>
</p>

---

## Overview

termchess launches directly into an offline terminal user interface with zero browser or network overhead. It renders 16&times;16 pixel-art pieces over the Kitty graphics protocol with automatic pure-text fallbacks, enforces full FIDE rules via `shakmaty`, and includes a built-in Negamax/Alpha-Beta chess engine. Play against the engine, a local opponent, or an external UCI engine &mdash; all from your terminal.

---

## Installation

### 1. Cargo (crates.io)

```bash
cargo install termchess
```

### 2. Quick install script (Linux x86_64)

```bash
curl -fsSL https://raw.githubusercontent.com/SachinyadavAug20/term-chess-rust/main/install.sh | sh
```

### 3. Prebuilt release binary

```bash
curl -fsSL https://github.com/SachinyadavAug20/term-chess-rust/releases/download/v0.1.0/termchess-v0.1.0-x86_64-unknown-linux-gnu.tar.gz -o termchess.tar.gz
curl -fsSL https://github.com/SachinyadavAug20/term-chess-rust/releases/download/v0.1.0/SHA256SUMS.txt -o SHA256SUMS.txt
sha256sum -c SHA256SUMS.txt
tar -xzf termchess.tar.gz && ./termchess
```

### 4. Build from source

```bash
git clone https://github.com/SachinyadavAug20/term-chess-rust.git
cd term-chess-rust/client
cargo build --release
./target/release/termchess
```

---

## Core Capabilities

**Keyboard-first input.** Home-row jump labels (`Space` / `;`), direct SAN algebraic typing with ghost previews (`e4`, `Nf3`, `exd5`, `O-O`, `e8=Q`), tactical square-control X-Ray (`x`), single-turn undo with engine feedback (`u`), and premove queueing.

**Engine and rules.** Built-in Alpha-Beta with quiescence search across four human-like Softmax tiers (`Easy` ~700, `Medium` ~1150, `Hard` ~1600, `Master` ~2000), local two-player `Pass & Play`, optional external UCI engine (`--engine`), and complete FIDE rule enforcement.

**Terminal rendering.** 16&times;16 pixel-art sprites for Kitty-compatible terminals (Kitty, Ghostty, WezTerm, iTerm2) with `pixel`, `unicode`, and `ascii` render modes (`--pieces` / `v`), four board themes (`s`), and local preference persistence (`~/.config/termchess/prefs.toml`).

---

## Controls Reference

| Key | Action |
|-----|--------|
| `Space` / `;` | Jump labels &mdash; select a piece, then its destination |
| Type a move | Direct SAN input with ghost preview (`e4`, `Nf3`, `O-O`, `e8=Q`) |
| Arrows + Enter | Move the cursor and confirm |
| `x` | Tactical X-Ray &mdash; square control and undefended pieces |
| `u` | Undo with engine feedback |
| `v` | Cycle piece style (`pixel` / `unicode` / `ascii`) |
| `s` | Cycle board theme |
| `f` | Flip the board |
| `?` | Open the built-in manual |
| `Ctrl+R` | Resign |
| `q` | Quit |

---

## CLI Options and Roadmap

```text
termchess [--pieces hd|pixel|unicode|ascii] [--engine PATH] [--version] [--help]
```

`v0.1.0` is offline-first. Online multiplayer is planned for a future release.

---

## License

MIT &mdash; see [`LICENSE`](LICENSE).
