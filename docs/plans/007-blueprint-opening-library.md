# Plan 007 — Blueprint / opening library (`l` key)

## Terminactory pattern
`terminactory/src/library.rs` — saved blueprints persist to a data dir (`~/.terminactory` library folder), shared across saves. Library pane overlays the map; game keeps running. Entries can be named, picked, deleted (armed → delete confirms).

## Current chess state
No library exists. Openings are not savable; no FEN persistence outside of saves.

## Proposed transformation
Add `client/src/library.rs`:
- `Blueprint { id, name, fen, pgn, created_at, source }`.
- Data dir: `~/.config/termchess/library/`, one JSON file per blueprint.
- `l` opens library pane overlaying the board; game keeps running behind it.
- Entries: named, pickable (load into new game or analyze position), deletable (armed → delete confirms).
- Seed with common openings: Italian Game, Sicilian Defense, Ruy Lopez, Queen's Gambit, King's Indian, etc.
- Save current position as blueprint from match screen.

## Files
- `client/src/library.rs` (new)
- `client/src/model.rs` (add `library_open: bool`, `selected_blueprint: Option<BlueprintId>`)
- `client/src/ui/library.rs` (new — library pane widget)
- `client/src/ui/mod.rs` (register library module)
- `client/src/view.rs` (render library overlay)
- `client/src/update.rs` (handle library messages)

## Tests
- `blueprint_save_and_load`
- `library_seed_openings_exist`
- `delete_blueprint_requires_confirm`
- `blueprint_json_round_trip`

## Acceptance
- `cargo test --lib` passes; `l` opens library; openings loadable; blueprints persist across launches.
