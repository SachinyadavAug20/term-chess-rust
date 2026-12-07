# Plan 012 — Idle hints + asides on status line

## Terminactory pattern
`terminactory/src/hints.rs` — diagnostics ("drill out of coal") and company asides ("Good coal. Dad would have wept.") cycle on the idle slot with pacing (hold 20s / show 12s / repeat 180s / max 3/session). Never replace an active message. Switched off together by a Hints setting.

## Current chess state
Status line shows static text ("Your turn", "Offline bot · ..."). No dynamic hints, no asides, no pacing, no hint setting.

## Proposed transformation
Add `client/src/hints.rs`:
- `Hint` enum: king_in_center, knight_on_rim, queen_en_prise, castle_rights_available, pawn_structure_weakness, bishop_pair, rook_on_seventh, etc.
- `Aside` enum: flavor lines per opening / piece / phase ("The Sicilian — sharp and ambitious", "Rooks belong on open files").
- `Facts` scan: count pieces, detect patterns from board each second.
- `Hints` session state: since/shown_at/shown counters, pacing constants, current hint/aside.
- Status line ranking: hint wins over aside; neither replaces check/stalemate/bot-thinking message.
- Hints setting (on/off) from Plan 002.

## Files
- `client/src/hints.rs` (new)
- `client/src/model.rs` (add `hints_open`, `hint_level`)
- `client/src/update.rs` (scan board each second; run Hints::update on Tick)
- `client/src/ui/status.rs` (render hint/aside in idle slot)
- `client/src/message.rs` (add `BoardMsg::HintShown`, `BoardMsg::HintDismissed`)

## Tests
- `hint_holds_then_shows_with_pacing`
- `aside_not_shown_before_aside_first`
- `hint_replaces_aside_when_both_ready`
- `hints_setting_off_suppresses_all`
- `check_message_outranks_hint`

## Acceptance
- `cargo test --lib` passes; hints appear after conditions hold; asides flavor the idle line; setting off suppresses both.
