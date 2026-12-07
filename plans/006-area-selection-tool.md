# Plan 006 — Area / selection tool (`c` key)

## Terminactory pattern
`terminactory/src/app.rs` `AreaStage` + `AreaVerb`: mark a rectangle with the cursor, then apply a verb — Copy, Remove, or Upgrade. Preview shows cost/parts before confirming (second key press).

## Current chess state
No area selection exists. Only single-square cursor and single-square selection (`selected_square`, `legal_targets`).

## Proposed transformation
Add area tool to `BoardModel`:
- `area_stage: AreaStage { None, Marking { origin }, Marked { rect } }`.
- `c` starts marking: move cursor to define rectangle corners; press `c` again to confirm the rect.
- Once marked, verb menu appears: Copy (FEN of selected squares to clipboard), Clear (deselect), Highlight (flash all squares), Analyze (show evaluation of position within rect).
- Preview line shows what the verb will do before a final confirm key.
- Escape/Backspace cancels.

## Files
- `client/src/model.rs` (add `area_stage: AreaStage` enum)
- `client/src/message.rs` (add `BoardMsg::AreaStart`, `AreaConfirm`, `AreaVerb`, `AreaCancel`)
- `client/src/update.rs` (handle area tool messages)
- `client/src/ui/board.rs` (render area rectangle overlay)
- `client/src/view.rs` (render verb menu hint)

## Tests
- `area_marking_defines_rect`
- `area_copy_produces_fen`
- `area_cancel_restores_normal_mode`
- `area_verb_preview_shown_before_confirm`

## Acceptance
- `cargo test --lib` passes; `c` enters area mode; rectangle marked on board; verb menu appears; Escape cancels.
