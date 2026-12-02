# Release

termchess is distributed through multiple channels:

| Channel | Install command |
|---------|-----------------|
| `cargo install` | `cargo install termchess` |
| Homebrew | `brew tap termchess/tap && brew install termchess` |
| AUR | `yay -S termchess-bin` |
| Nix | `nix run github:termchess/chess` |
| Universal installer | `curl -fsSL https://github.com/termchess/chess/releases/latest/download/termchess-installer.sh \| sh` |
| PowerShell | `powershell -c "irm https://github.com/termchess/chess/releases/latest/download/termchess-installer.ps1 \| iex"` |

All release builds bake `DEFAULT_SERVER_URL = "wss://termchess.fly.dev/ws"`.
Override at runtime with `--server` or `TERMCHESS_SERVER`.

Release artifacts are produced by [cargo-dist](https://github.com/nabob-dev/cargo-dist)
on every `v*` tag. See `.github/workflows/release.yml`.
