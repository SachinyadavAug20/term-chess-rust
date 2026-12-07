# Plan 002 — Persistent settings via `settings.json`

## Terminactory pattern
`terminactory/src/settings.rs` — `Settings` struct serde-serialized to `settings.json`. Each field is its own `Choice` enum with `.step(±1)`. A `Row` list drives a scrollable settings pane (`g` key). Presets: Dense / Calm / Custom — changing a bundled field bumps to Custom; switching back to a preset restores its values. Unknown fields ignored; bad values fall back individually with a note.

## Current chess state
`client/src/config.rs` holds `Config` built from CLI flags + env. No persistent settings file, no settings pane, no presets, no per-field fallback tolerance.

## Proposed transformation
Add `client/src/settings.rs` with:
- `Settings` struct: piece_style, board_theme, color_choice, clock_style, hint_level, small_pane (Auto/Always/Never), square_margin, move_animation (on/off), sound (on/off), layout preset (Dense/Compact).
- `Choice` trait with `step()` wrapping round.
- `ROWS: &[Row]` driving a scrollable settings pane (`g` key). Each row: name, help, value fn, change fn, enabled fn.
- Presets: `Dense` (full sidebar + graphs), `Compact` (board-only), `Calm` (hints off, no animation).
- `load_or_create(path)`: per-field fallback, bad value → default + note, unknown fields ignored, layout consistency check (Custom if hand-edited).
- Wire into `Config` so `--pieces`/`--color` still override, but `settings.json` is the source of truth for non-CLI fields.

## Files
- `client/src/settings.rs` (new)
- `client/src/config.rs` (merge Settings into Config / load settings.json)
- `client/src/ui/settings.rs` (new — settings pane widget)
- `client/src/ui/mod.rs` (register settings module)
- `client/src/view.rs` (render settings overlay)
- `client/src/update.rs` (handle settings pane messages)

## Tests
- `settings_round_trip`
- `defaults_are_sensible`
- `missing_file_is_created_with_defaults`
- `unknown_and_missing_fields_are_fine`
- `a_bad_value_falls_back_alone`
- `preset_switch_restores_defaults`
- `hand_edit_makes_layout_custom`

## Acceptance
- `cargo test --lib` passes; `cargo clippy -D warnings` clean; `g` opens settings pane; settings persist across launches; corrupt `settings.json` falls back per-field with a note.
