<p align="center">
  <img src="docs/assets/logo.svg" alt="termchess" width="84" />
</p>

# termchess

Keyboard-first terminal chess in Rust. Opens instantly, works offline, no browser needed.

<p align="center">
  <a href="https://github.com/termchess/chess/releases/tag/v0.1.0">v0.1.0</a> ·
  <a href="LICENSE">MIT</a> ·
  <a href="https://www.rust-lang.org">Rust</a>
</p>

---

## What it is

termchess is a keyboard-first chess client that runs right in your terminal — Kitty, Ghostty, WezTerm, or any other. Play a quick game against the built-in engine or a local opponent without touching the mouse, without a browser, and without a network connection.

## What's inside (`v0.1.0`)

- **Keyboard-first controls** — Home-row Jump Labels (`Space` / `;`), direct SAN typing with ghost preview (`e4`, `Nf3`, `exd5`, `O-O`, `e8=Q`), tactical X-Ray (`x`), Undo with a one-line coach tip (`u`), and premove queueing.
- **Built-in engine & full FIDE rules** — Negamax + Alpha-Beta + Quiescence search with four Softmax difficulty levels (`Easy` to `Master`), local `Pass & Play`, optional external UCI engine (`--engine`), and full FIDE rules via `shakmaty` (castling, en passant, promotions, threefold repetition, 50-move draw).
- **Crisp terminal visuals** — 16×16 pixel-art pieces over the Kitty graphics protocol with automatic `pixel`, `unicode`, and `ascii` fallbacks, four board skins, and saved preferences (`~/.config/termchess/prefs.toml`).
- **Online multiplayer** — coming soon. Matchmaking, friend rooms, and in-match chat are not part of `v0.1.0`.

---

## Install & Run

**Linux binary (`v0.1.0`)**

```bash
curl -fsSL https://github.com/termchess/chess/releases/download/v0.1.0/termchess-v0.1.0-x86_64-unknown-linux-gnu.tar.gz -o termchess.tar.gz
curl -fsSL https://github.com/termchess/chess/releases/download/v0.1.0/SHA256SUMS.txt -o SHA256SUMS.txt
sha256sum -c SHA256SUMS.txt
tar -xzf termchess.tar.gz && ./termchess
```

**From source**

```bash
cd client && cargo build --release
./target/release/termchess
```

---

## Quick Controls

| Key | Action |
|-----|--------|
| `Space` / `;` | Jump Labels — select a piece, then its destination |
| Type a move | Direct SAN input with ghost preview (`e4`, `Nf3`, `O-O`, `e8=Q`) |
| `x` | Tactical X-Ray — square control and undefended pieces |
| `u` | Undo with a one-line coach tip |
| `v` | Cycle piece style (`pixel` / `unicode` / `ascii`) |
| `s` | Cycle board skin |
| `f` | Flip the board |
| `?` | Open the built-in manual |
| `Ctrl+R` | Resign |

---

<!-- Optional: drop a clean screenshot here and reference it with an `![screenshot](docs/assets/screenshot.png)` tag. -->

---

MIT — see [`LICENSE`](LICENSE).
