<p align="center">
  <img src="docs/assets/logo.svg" width="72" height="72" alt="termchess" />
</p>

<h1 align="center">termchess</h1>

<p align="center">
  Keyboard-first offline terminal chess in pure Rust.<br />
  16×16 pixel art · Jump labels · SAN typing · Built-in Alpha-Beta engine
</p>

<p align="center">
  <a href="https://github.com/SachinyadavAug20/term-chess-rust/releases/tag/v0.1.0">v0.1.0</a> ·
  <a href="https://crates.io/crates/termchess">crates.io</a> ·
  <a href="LICENSE">MIT License</a> ·
  Rust
</p>

---

## Overview

termchess opens straight into an offline terminal UI with zero browser or network overhead. Play against a built-in engine, a local opponent, or an external UCI engine using keyboard shortcuts or mouse clicks.

---

## Install

**Cargo (`crates.io`):**

```bash
cargo install termchess
```

**Quick Script (Linux x86_64):**

```bash
curl -fsSL https://raw.githubusercontent.com/SachinyadavAug20/term-chess-rust/main/install.sh | sh
```

**Release Binary (`v0.1.0`):**

```bash
curl -LO https://github.com/SachinyadavAug20/term-chess-rust/releases/download/v0.1.0/termchess-v0.1.0-x86_64-unknown-linux-gnu.tar.gz
curl -LO https://github.com/SachinyadavAug20/term-chess-rust/releases/download/v0.1.0/SHA256SUMS.txt
sha256sum -c SHA256SUMS.txt
tar -xzf termchess-v0.1.0-x86_64-unknown-linux-gnu.tar.gz
./termchess-v0.1.0-x86_64-unknown-linux-gnu/termchess
```

**From Source:**

```bash
git clone https://github.com/SachinyadavAug20/term-chess-rust.git
cd term-chess-rust/client
cargo build --release
./target/release/termchess
```

---

## Highlights

| Area | Details |
| --- | --- |
| **Input** | Home-row jump labels (`Space` / `;`), direct SAN typing with ghost preview (`Nf3`, `O-O`, `e8=Q`), tactical X-Ray (`x`), undo with coach tip (`u`), premoves |
| **Engine** | Negamax + Alpha-Beta + Quiescence search across 4 Softmax tiers (`Easy ~700` to `Master ~2000`), `Pass & Play`, optional external UCI (`--engine`) |
| **Rules** | Full FIDE compliance via `shakmaty` — castling, en passant, promotions, checkmate, stalemate, threefold repetition, 50-move rule |
| **Display** | 16×16 pixel-art sprites over Kitty graphics protocol with `pixel`, `unicode`, and `ascii` modes (`v` / `--pieces`), 4 board skins (`s`) |
| **Config** | Local preference persistence in `~/.config/termchess/prefs.toml` |

---

## Controls

| Key | Action |
| --- | --- |
| `Space` / `;` | Jump labels (piece → destination) |
| `e4`, `Nf3`, `O-O` | Type SAN move directly with ghost preview |
| `Arrows` + `Enter` | Move cursor and select square |
| `x` / `u` | Toggle tactical X-Ray / Undo with coach feedback |
| `v` / `s` / `f` | Cycle piece style / Cycle board skin / Flip board |
| `?` / `Ctrl+R` / `q` | Open manual / Resign / Quit |

---

## CLI & Project Structure

```bash
termchess [--pieces hd|pixel|unicode|ascii] [--engine PATH] [--version] [--help]
```

```
client/src/chess/
client/src/ui/
docs/assets/logo.svg
install.sh
```

v0.1.0 is offline-first; online multiplayer is planned next.

## License

MIT — see `LICENSE`.
