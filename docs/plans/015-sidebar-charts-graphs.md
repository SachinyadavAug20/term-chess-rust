# Plan 015 — Sidebar charts / move history graph

## Terminactory pattern
`terminactory/src/graph.rs` + `history.rs` — sidebar earnings charts (money/research/both), range pills (seconds/minutes/hours/days), scrollable history page. Graph gives way first when sidebar shrinks.

## Current chess state
`client/src/ui/history.rs` has a basic HistoryWidget (move list). No charts, no range pills, no scrollable per-move FEN page, no graph that yields to sidebar constraints.

## Proposed transformation
Expand `client/src/ui/history.rs` + add `client/src/ui/graph.rs`:
- Sidebar bar chart: clock time remaining per side over the game (money analog), or move count per minute (research analog).
- Range pills: Seconds / Minutes / Hours / Days (game-length analog).
- Scrollable history page: move list with FEN per move, clickable to jump back to that position (read-only replay).
- Graph gives way first when sidebar shrinks (compact view drops it).
- Click a move in history → preview position (doesn't change live game).

## Files
- `client/src/ui/graph.rs` (new)
- `client/src/ui/history.rs` (expand: range pills, clickable FEN jumps)
- `client/src/model.rs` (add `history_graph_range`, `history_scroll`, `preview_fen`)
- `client/src/view.rs` (render graph + history in sidebar)
- `client/src/update.rs` (record clock samples each tick; handle history navigation)

## Tests
- `graph_yields_when_sidebar_narrow`
- `history_page_shows_fen_per_move`
- `range_pills_change_granularity`
- `click_history_move_previews_position`

## Acceptance
- `cargo test --lib` passes; sidebar shows clock graph; history page scrollable; graph hides in compact view.
