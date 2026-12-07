# Plan 008 — Pause / speed controls (`p`, `]`, `[`)

## Terminactory pattern
`terminactory/src/app.rs`: `paused: bool`, `speed: u32` (1–8). Faster/Slower double/halve. Idle clocks tick at speed.

## Current chess state
Clocks tick at a fixed 250ms tick. No pause, no speed control, no animation speed control.

## Proposed transformation
Add to `BoardModel`:
- `paused: bool`, `move_animation_speed: u32` (1–8).
- `p` toggles pause (both clocks freeze; bot thinking pauses).
- `]` doubles speed, `[` halves speed (clamps 1–8). Affects move animation duration, clock decrement rate (tick multiplier), bot think timer scaling.
- Status line shows "PAUSED" or "2×" when non-default.

## Files
- `client/src/model.rs` (add `paused`, `move_animation_speed`)
- `client/src/update.rs` (handle `Msg::Pause`, `Msg::Faster`, `Msg::Slower`; scale tick/animation/timer by speed)
- `client/src/message.rs` (add `BoardMsg::Pause`, `BoardMsg::SetSpeed`)
- `client/src/view.rs` (show pause/speed in status line)
- `client/src/ui/anim.rs` (scale animation duration by speed)

## Tests
- `pause_freezes_clocks`
- `speed_doubles_animation_rate`
- `speed_clamps_to_one_and_eight`
- `pause_status_line_shown`

## Acceptance
- `cargo test --lib` passes; `p` pauses; `]`/`[` change speed; status reflects current state.
