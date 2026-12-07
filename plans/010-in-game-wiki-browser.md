# Plan 010 — In-game wiki / browser (`b` key)

## Terminactory pattern
`terminactory/src/web.rs` + `wiki.rs` — `termweb`: tabs, back/forward, history, bookmarks, search. Wiki pages per piece/opening with recipes, prices, research position. Forums/sites add lore. Clickable links, foldable posts, sign-in forms.

## Current chess state
No wiki or browser. Help is static text; no hypertext reference.

## Proposed transformation
Add `client/src/wiki.rs` + `client/src/ui/wiki.rs`:
- In-game hypertext wiki: tabs, back/forward, history, bookmarks, search.
- Pages per piece (how each moves, typical squares), per opening (Italian, Sicilian, Ruy Lopez, Queen's Gambit), per tactic (pin, fork, skewer, discovered attack), plus basic rules.
- Clickable links, foldable long pages, "press any key to close" or dedicated close key.
- Read-only reference; doesn't interrupt play.
- Data: embedded markdown-ish files or compiled-in strings; no network required.

## Files
- `client/src/wiki.rs` (new — page data + navigation)
- `client/src/ui/wiki.rs` (new — wiki widget)
- `client/src/model.rs` (add `wiki_open: bool`, `wiki_page: Option<String>`, `wiki_history: Vec<String>`)
- `client/src/ui/mod.rs` (register wiki module)
- `client/src/view.rs` (render wiki overlay)
- `client/src/update.rs` (handle wiki navigation)

## Tests
- `wiki_page_loads_and_renders`
- `wiki_back_forward_history`
- `wiki_search_filters_pages`
- `wiki_close_returns_to_game`

## Acceptance
- `cargo test --lib` passes; `b` opens wiki; piece/opening/tactic pages render; back/forward/search work.
