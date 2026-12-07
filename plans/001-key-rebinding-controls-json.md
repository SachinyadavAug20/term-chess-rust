# Plan 001 — Rebinding keys via `controls.json`

## Terminactory pattern
`terminactory/src/controls.rs` — every action maps to a `Vec<KeyCode>`, loaded from `controls.json` with conflict detection. Falls back per-action to defaults, ignores unknown fields, never crashes on a bad file. Two actions sharing a key → warning note.

## Current chess state
Key handling is hardcoded in `client/src/input.rs` and `update.rs`. There is no config file, no rebinding, no conflict detection, no "bad file → defaults with note" safety.

## Proposed transformation
Add `client/src/controls.rs` with:
- `Action` enum (MoveCursor, SelectSquare, PromoteQueen/Rook/Bishop/Knight, CyclePieceStyle, Resign, Help, Settings, Undo, AreaSelect, Copy, Quit, ...).
- `Controls { binds: Vec<(Action, Vec<KeyCode>)> }` loaded from `~/.config/termchess/controls.json`.
- `load_or_create(path)`: creates file with defaults if missing; on bad JSON returns defaults + note; per-field fallback; conflict report.
- `action(code) -> Option<Action>`, `label(action) -> String`, `key(action) -> String` for on-screen hints.
- Wire `Msg::Input` → `Controls::action` → `update` in `update.rs`.

## Files
- `client/src/controls.rs` (new)
- `client/src/message.rs` (add Action-mapped Msg variants if needed)
- `client/src/update.rs` (route `Controls::action` into update)
- `client/src/app.rs` (pass controls into model, reload on settings change)

## Tests
- `controls_file_rebinds_keys`
- `no_two_actions_share_a_default_key`
- `missing_file_is_created_with_defaults`
- `a_bad_file_gives_defaults_and_a_note`
- `a_file_that_binds_a_key_elsewhere_gets_a_note`

## Acceptance
- `cargo test --lib` passes; `cargo clippy -D warnings` clean; running `termchess` creates `controls.json` on first launch; editing it rebinds keys without restart required.
