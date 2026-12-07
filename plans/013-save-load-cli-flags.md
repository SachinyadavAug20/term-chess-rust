# Plan 013 — Save / load + CLI flags

## Terminactory pattern
`terminactory/src/saves.rs` — saves in `~/.terminactory`. `tfac --saves`, `tfac [n]`, `tfac --new`, `tfac --demo`. Ctrl+S saves. Saves survive uninstall.

## Current chess state
No save/load system exists. Games are ephemeral; offline bot progress lost on close. No `--saves`/`--new`/`--demo` flags.

## Proposed transformation
Add `client/src/saves.rs`:
- Save dir: `~/.config/termchess/saves/`, one JSON file per save (FEN, clocks, move history, settings snapshot, timestamp).
- `SaveMetadata { id, name, fen, ply, white_ms, black_ms, result, saved_at }`.
- CLI: `chess --saves` list saves; `chess [n]` open save N; `chess --new` fresh game; `chess --demo` demo position (e.g. a famous puzzle).
- Ctrl+S saves current game; auto-save on quit.
- Save survives uninstall (persisted to disk).
- Load validates FEN; corrupt save → error note, defaults to new game.

## Files
- `client/src/saves.rs` (new)
- `client/src/model.rs` (add `save_id: Option<String>`)
- `client/src/update.rs` (handle `Msg::Save`, `Msg::LoadSave`, `Msg::NewGame`, `Msg::DemoGame`)
- `client/src/message.rs` (add save/load Msg variants)
- `client/src/command.rs` (add `Cmd::Save`, `Cmd::LoadSave`)
- `client/src/main.rs` / `client/src/app.rs` (handle new CLI flags)
- `client/src/view.rs` (render saves list overlay)

## Tests
- `save_and_load_round_trip`
- `saves_list_ordered_by_timestamp`
- `corrupt_save_falls_back_to_new_game`
- `demo_position_loads_valid_fen`
- `ctrl_s_saves_current_game`

## Acceptance
- `cargo test --lib` passes; `chess --saves` lists; `chess 1` opens save; Ctrl+S saves; reload restores position.
