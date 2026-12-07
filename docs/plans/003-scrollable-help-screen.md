# Plan 003 — Scrollable help screen (`?` key)

## Terminactory pattern
`terminactory/src/app.rs` `help` flag: full-screen key list, taller than one screen → scrollable with PgUp/PgDn. Hints show default keys from controls.json. Any other key closes.

## Current chess state
`client/src/ui/help.rs` has a basic `HelpOverlay` (static text). No scrolling, no dynamic key display from controls.json, no full-screen mode.

## Proposed transformation
Rewrite `client/src/ui/help.rs` as `HelpOverlay`:
- Full-screen overlay showing all bound actions with current chords (from `Controls`).
- Scrollable with PgUp/PgDn / arrow keys when content exceeds screen height.
- Grouped sections: Navigation, Match, Game, UI, System.
- Shows "press any key to close" at bottom.
- Keys sourced from `controls.json` via `Controls::label(action)`.

## Files
- `client/src/ui/help.rs` (rewrite)
- `client/src/model.rs` (keep `show_help` bool; add help_scroll offset)
- `client/src/update.rs` (route PgUp/PgDn to help scroll)
- `client/src/view.rs` (already renders overlay; ensure full-screen)

## Tests
- `help_overlay_shows_all_actions`
- `help_scroll_wraps_at_bounds`
- `help_uses_current_key_chords`

## Acceptance
- `cargo test --lib` passes; `?` opens full-screen scrollable help; PgUp/PgDn scroll; content reflects `controls.json` rebinds.
