# Plan 014 — Mouse support

## Terminactory pattern
crossterm mouse events handled throughout: clicks place/remove, wheel scrolls panes, double-clicks toggle fullscreen (browser).

## Current chess state
`client/src/app.rs` enables mouse capture and routes `Event::Mouse` → `Msg::Mouse`, but `update.rs` does not act on mouse events. No click-to-move, no wheel scrolling.

## Proposed transformation
Wire mouse events in `update.rs`:
- Click a square → select / move (same as keyboard cursor + Enter).
- Click move-list entry → jump to that position in history.
- Wheel on move list / settings pane / help → scroll.
- Wheel on board → nudge cursor (optional).
- Double-click → toggle fullscreen (if terminal supports).
- Right-click → context-ish: toggle attack view or open command palette (optional).
- Graceful fallback: if mouse not supported, keyboard-only works unchanged.

## Files
- `client/src/update.rs` (handle `Msg::Mouse` with click/wheel)
- `client/src/message.rs` (add `BoardMsg::SquareClicked`, `Msg::ScrollUp/Down`)
- `client/src/ui/board.rs` (expose square-from-coord helper)
- `client/src/ui/history.rs` (wheel scroll)
- `client/src/ui/settings.rs` (wheel scroll)
- `client/src/ui/help.rs` (wheel scroll)

## Tests
- `mouse_click_selects_square`
- `mouse_wheel_scrolls_move_list`
- `mouse_double_click_toggles_fullscreen`
- `keyboard_still_works_without_mouse`

## Acceptance
- `cargo test --lib` passes; clicking squares moves pieces; wheel scrolls lists; keyboard-only fallback intact.
