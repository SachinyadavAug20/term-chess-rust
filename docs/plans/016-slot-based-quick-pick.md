# Plan 016 — Slot-based quick-pick (number keys)

## Terminactory pattern
`terminactory/src/app.rs` `slots()`: categories each hold numbered slots; pressing a slot's number again cycles between kinds in that slot. Price/size/facing shown on pick.

## Current chess state
Piece style cycled with `v` (braille→unicode→block→ascii). No slot-based quick-pick for board theme, clock style, or other settings.

## Proposed transformation
Add `client/src/ui/slots.rs`:
- Number keys 1–9 open a quick-pick menu overlay.
- Slots: 1=piece style, 2=board theme, 3=clock style, 4=move animation, 5=hint level, 6=layout mode, 7=attack view, 8=resign, 9=help.
- Pressing a slot's number again cycles between options in that slot (like terminactory slots).
- Menu shows current value and next value on pick.
- Selection applies immediately; menu closes after pick or after timeout.

## Files
- `client/src/ui/slots.rs` (new)
- `client/src/model.rs` (add `slot_menu_open`, `slot_idx`)
- `client/src/update.rs` (handle number keys → slot open/cycle)
- `client/src/view.rs` (render slot menu overlay)
- `client/src/ui/mod.rs` (register slots module)

## Tests
- `slot_open_shows_options`
- `slot_repress_cycles_options`
- `slot_pick_applies_immediately`
- `slot_menu_closes_after_pick`

## Acceptance
- `cargo test --lib` passes; number keys open quick-pick; re-press cycles; pick applies immediately.
