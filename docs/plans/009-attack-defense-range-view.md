# Plan 009 — Attack / defense range view

## Terminactory pattern
`terminactory/src/ui.rs` `power_view` toggle: highlights powered area (blue). Regional vs global grid under cursor when on power source/machine.

## Current chess state
No attack/defense visualization. Only legal move dots and last-move highlight.

## Proposed transformation
Add `attack_view: AttackView` toggle to `BoardModel`:
- Key toggles: Off / Friendly Defense / Enemy Attack / Both.
- Squares attacked by side to move highlighted in red-tint overlay; squares defended by friendly pieces highlighted in green-tint overlay.
- When a piece is selected, show only that piece's attacks/defenses.
- Works with braille/unicode/block/ascii piece styles (overlay is background tint, not piece replacement).
- King safety: king's square flashes red if attacked.

## Files
- `client/src/model.rs` (add `attack_view: AttackView` enum)
- `client/src/message.rs` (add `BoardMsg::ToggleAttackView`)
- `client/src/update.rs` (compute attacked squares from board; handle toggle)
- `client/src/ui/board.rs` (render attack/defense tint overlays)
- `client/src/chess/board.rs` (add `attacked_squares(color)` helper if not present)

## Tests
- `attack_view_toggle_cycles_modes`
- `king_attacked_shows_red`
- `defended_square_shows_green`
- `attack_view_respects_selected_piece`

## Acceptance
- `cargo test --lib` passes; toggle highlights attacks/defenses; king in check shows red; overlay doesn't interfere with piece rendering.
