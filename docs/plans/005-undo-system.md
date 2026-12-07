# Plan 005 — Undo last move (`z` key)

## Terminactory pattern
`terminactory/src/app.rs` `last_removed` / `last_upgrade`: the last area deconstruct or upgrade can be undone (session-only, not saved). `z` restores what was taken.

## Current chess state
No undo exists. Once a move is applied via `BoardMsg::MovePlayed`, it cannot be reversed within the session.

## Proposed transformation
Add undo stack to `BoardModel`:
- `undo_stack: Vec<UndoFrame>` where each frame stores the full pre-move state (FEN, side_to_move, clocks, move_history, captured pieces, last_move).
- `z` key pops the last frame and restores it (session-only, not persisted to saves).
- Undo available for player moves and local bot moves; not for online opponent moves (server authority).
- Status line flash: "Undone 1.e4 e5" or "Nothing to undo".
- Limit stack depth (e.g., 50) to bound memory.

## Files
- `client/src/model.rs` (add `undo_stack`, `undo_depth` constant)
- `client/src/update.rs` (push frame before move; handle `Msg::Undo`)
- `client/src/message.rs` (add `BoardMsg::Undo`)
- `client/src/view.rs` (show undo hint in status line)

## Tests
- `undo_restores_pre_move_state`
- `undo_after_bot_move`
- `undo_stack_depth_limit`
- `undo_empty_stack_no_op`
- `undo_does_not_affect_online_opponent_moves`

## Acceptance
- `cargo test --lib` passes; `z` undoes the last move in offline/local-bot games; status flash confirms; stack bounded.
