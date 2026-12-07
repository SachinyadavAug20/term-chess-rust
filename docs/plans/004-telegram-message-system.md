# Plan 004 — Telegram / agent message system

## Terminactory pattern
`terminactory/src/mail.rs` — in-game telegrams arrive while playing. Show as a box over the map (small pane) or in the sidebar (full view), style: Sidebar / Note / Ticker (setting). A `log` keeps all messages; `i` opens the log, `n` reads newest, `z`/`Shift+n` dismiss. "While you were away" summary on return.

## Current chess state
`client/src/message.rs` defines `Msg` / `BoardMsg` / `LobbyMsg`. There is no persistent message log, no telegram box, no "while you were away" summary, no per-message styling.

## Proposed transformation
Add `client/src/message_log.rs` + `client/src/ui/telegram.rs`:
- `Telegram { id, from, text, timestamp, read, style }` stored in `Model.telegrams: VecDeque`.
- Incoming events: opponent move made, draw offered/resigned, bot move completed, game saved, connection restored, "while you were away" summary.
- Telegram widget: box over board (compact) or bottom of sidebar (full), style Sidebar/Note/Ticker from settings.
- `i` opens message log (scrollable list), `n` reads newest, `z`/`Shift+n` dismiss current.
- On app return after close: show centered "While you were away" box summarizing moves played, clock time accrued, bot moves made.

## Files
- `client/src/message_log.rs` (new)
- `client/src/ui/telegram.rs` (new)
- `client/src/model.rs` (add `telegrams: VecDeque<Telegram>`, `telegram_log_open`, `away_summary: Option<String>`)
- `client/src/update.rs` (handle telegram messages)
- `client/src/view.rs` (render telegram overlay)
- `client/src/ui/mod.rs` (register telegram module)

## Tests
- `telegram_log_keeps_all_messages`
- `newest_telegram_marked_unread`
- `away_summary_built_on_return`
- `telegram_style_toggle_changes_render`

## Acceptance
- `cargo test --lib` passes; telegrams appear during play; `i`/`n`/`z` work; "while you were away" summary shows after offline bot sessions.
