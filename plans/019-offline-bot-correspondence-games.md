# Plan 019 — Offline bot / correspondence games

## Terminactory pattern
Idle earning "while you were away" + offline bot (terminactory + existing chess `OfflineBot`). Factory keeps earning while closed; on return a summary waits.

## Current chess state
`client/src/chess/bot.rs` `OfflineBot` exists; `update.rs` handles bot think timer mid-session. But bot games are not persisted across launches; no "while you were away" summary; no correspondence clock accrual.

## Proposed transformation
Extend offline bot play:
- Persist bot games in saves (Plan 013): FEN, clocks, move history, whose turn, bot think state.
- On app return: resume bot think timer from saved state; show "while you were away" summary (bot moves made, clock time accrued).
- Correspondence mode: bot moves after a configurable delay (hours/days), not instantly; clock accrues real time.
- Bot think timer persists across launches (save `bot_move_timer_ms` remaining).

## Files
- `client/src/saves.rs` (include bot state in save)
- `client/src/model.rs` (add `correspondence_mode`, `bot_game_id`)
- `client/src/update.rs` (resume bot timer on load; accrue correspondence time)
- `client/src/message_log.rs` (telegram when bot moves — Plan 004)
- `client/src/ui/status.rs` (show "bot thinking…" or "correspondence: your move in Xh")

## Tests
- `bot_game_persists_across_launch`
- `correspondence_clock_accrues_real_time`
- `bot_telegram_on_move`
- `away_summary_includes_bot_moves`

## Acceptance
- `cargo test --lib` passes; offline bot game survives restart; correspondence mode works; summary on return.
