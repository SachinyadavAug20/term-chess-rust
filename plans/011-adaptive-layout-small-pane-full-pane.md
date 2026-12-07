# Plan 011 — Adaptive small-pane / full-pane layout

## Terminactory pattern
`terminactory/src/ui.rs`: below SMALL_W/SMALL_H (120×30) the sidebar drops and the map fills the pane (ticker + status lines). `m`/`settings` force Auto/Always/Never. Full view needs FULL_MIN_W/FULL_MIN_H.

## Current chess state
`client/src/ui/board.rs` `pick_cell_geometry` chooses cell size by width only (8×4 / 6×3 / 4×2). No sidebar drop, no adaptive layout, no Auto/Always/Never setting, no minimum-size fallback.

## Proposed transformation
Add layout adaptation to view:
- `LayoutMode { Auto, AlwaysFull, AlwaysCompact }` setting (from Plan 002 settings).
- Below `SMALL_W × SMALL_H` (e.g. 100×32): drop sidebar; board fills pane; one-line ticker + status at bottom.
- Above: sidebar with move list, clock, captured pieces.
- `FULL_MIN_W / FULL_MIN_H`: even "AlwaysFull" falls back to compact when too small to draw.
- Cell geometry chosen after layout decision (large/medium/compact tiles).
- `m` key toggles mode for current session (settings persist choice).

## Files
- `client/src/model.rs` (add `layout_mode`, `compact_now`)
- `client/src/settings.rs` (add layout preset row)
- `client/src/view.rs` (split logic: compact vs full)
- `client/src/ui/board.rs` (reuse pick_cell_geometry; honor compact)
- `client/src/ui/status.rs` (ticker + status line for compact)
- `client/src/update.rs` (handle `m` key toggle)

## Tests
- `compact_below_threshold`
- `full_above_threshold`
- `always_full_falls_back_when_too_small`
- `layout_mode_persists_in_settings`

## Acceptance
- `cargo test --lib` passes; small terminal → board-only compact view; large terminal → sidebar + board; `m` toggles; minimum size respected.
