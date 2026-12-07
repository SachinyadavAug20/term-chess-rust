# Plan 020 — Status-line priority ranking

## Terminactory pattern
`terminactory/src/ui.rs` `status_slot` ranks four claimers vying for the idle slot: real message > stuck-machine reason > hint > aside. Only the highest shows at once.

## Current chess state
Status line shows static text; hints/asides don't exist yet (Plan 012). No priority ranking; no mechanism to prevent a hint from hiding "it's your turn" or a bot-thinking notice.

## Proposed transformation
Add `client/src/ui/status_slot.rs`:
- `StatusSlot` enum ranked: `Message` (check/stalemate/resign/draw offered) > `Reason` (bot thinking / time warning / connection lost) > `Hint` (Plan 012) > `Aside` (Plan 012).
- `StatusLine` holds current highest-priority item; lower-priority items wait.
- When a higher-priority item appears, it displaces the lower; when it expires, the next waits its turn.
- Each item has expiry; hints fade by themselves; messages stay until dismissed.
- Render in `client/src/ui/status.rs`.

## Files
- `client/src/ui/status_slot.rs` (new)
- `client/src/ui/status.rs` (use StatusSlot for idle line)
- `client/src/model.rs` (add `status_slot: StatusSlot`)
- `client/src/update.rs` (manage status slot priority on each msg/tick)
- `client/src/message.rs` (add `BoardMsg::StatusMessage`, `StatusReason`)

## Tests
- `message_outranks_hint`
- `hint_outranks_aside`
- `expired_item_reveals_next_waiting`
- `bot_thinking_reason_outranks_hint`

## Acceptance
- `cargo test --lib` passes; status line shows highest-priority item; lower items wait; no flicker between hint and message.
