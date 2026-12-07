# Lessons from terminactory (gitlab.com/snipedbywifi/terminactory)

Cloned and studied the source. Key patterns worth porting to the chess TUI:

## 1. Rebinding keys via `controls.json`
`controls.rs`: every action maps to a `Vec<KeyCode>`, loaded from `~/.terminactory/controls.json` with conflict detection (two actions sharing a key → warning note). Falls back per-action to defaults, ignores unknown fields, never crashes on a bad file.

## 2. Persistent settings pane (`settings.json`)
`settings.rs`: a `Settings` struct serde-serialized to `settings.json`. Each field is its own `Choice` enum with `.step(±1)`. A `Row` list drives a scrollable settings pane (`g` key). Layout presets: Dense / Calm / Custom — changing a bundled field bumps to Custom; switching back to a preset restores its values. Unknown fields ignored; bad values fall back individually with a note.

## 3. Scrollable help screen (`?` key)
`app.rs` `help` flag: full-screen key list, taller than one screen → scrollable with PgUp/PgDn. Hints show default keys from controls.json.

## 4. Telegram / agent message system
`mail.rs`: in-game telegrams (agent messages) arrive while playing. They show as a box over the map (small pane) or in the sidebar (full view), with style: Sidebar / Note / Ticker. A `log` keeps all messages; `i` opens the log, `n` reads the newest, `z`/`Shift+n` dismiss. "While you were away" summary on return.

## 5. Undo (`z` key)
`app.rs` `last_removed` / `last_upgrade`: the last area deconstruct or upgrade can be undone (session-only, not saved). `z` restores what was taken.

## 6. Area / selection tool (`c` key)
`app.rs` `AreaStage`: mark a rectangle with the cursor, then apply a verb — Copy, Remove, or Upgrade. Preview shows cost/parts before confirming (second key press).

## 7. Blueprint library (`l` key)
`library.rs`: saved blueprints persist to a data dir (`~/.terminactory` library folder), shared across saves. Library pane overlays the map; game keeps running. Entries can be named, picked, deleted (armed → delete confirms).

## 8. Pause / speed controls (`p`, `]`, `[`)
`app.rs`: `paused: bool`, `speed: u32` (1–8). Faster/Slower double/halve. Idle clocks tick at speed.

## 9. Power-range view toggle (`v` key)
`app.rs` `power_view`: highlights powered area (blue). Useful for chess: show attack/defense ranges, legal-move highlights, king safety zones.

## 10. In-game browser / wiki (`b` key)
`web.rs`, `wiki.rs`: `termweb` — tabs, back/forward, history, bookmarks, search. Wiki pages per piece/opening with recipes, prices, research position. Forums/sites add lore. Clickable links, foldable posts, sign-in forms.

## 11. Adaptive small-pane / full-pane layout
`ui.rs`: below SMALL_W/SMALL_H (120×30) the sidebar drops and the map fills the pane (ticker + status lines). `m`/`settings` force Auto/Always/Never. Full view needs FULL_MIN_W/FULL_MIN_H.

## 12. Hints + asides on idle status line
`hints.rs`: diagnostics ("drill out of coal") and company asides ("Good coal. Dad would have wept.") cycle on the idle slot with pacing (hold/show/repeat/max-shows). Never replace an active message. Switched off together by a Hints setting.

## 13. Persistent save / load with CLI flags
`saves.rs`: saves in `~/.terminactory`. `tfac --saves`, `tfac [n]`, `tfac --new`, `tfac --demo`. Ctrl+S saves. Saves survive uninstall.

## 14. Mouse support
Crossterm mouse events handled throughout: clicks place/remove, wheel scrolls panes, double-clicks toggle fullscreen (browser).

## 15. Sidebar earnings charts (money / research / both)
`graph.rs` + `history.rs`: stacked bar charts under the build menu, range pills (seconds/minutes/hours/days), scrollable history page. Gives way before anything else when the sidebar shrinks.

## 16. Slot-based build menu (number keys 1-9)
`app.rs` `slots()`: categories each hold numbered slots; pressing a slot's number again cycles between kinds in that slot. Price/size/facing shown on pick.

## 17. Custom glyphs / icons (ASCII vs Nerd Font)
`settings.rs` `Icons::Ascii` / `Icons::Nerd`, plus `~/.terminactory/glyphs.json` per-glyph overrides. Chess: Staunton braille vs ASCII `♚` vs custom piece glyphs.

## 18. Schema-tolerant config loading
Every config field loads independently: one bad value costs only that setting, with a note. Unknown fields ignored. Old files load with defaults for missing fields.

## 19. Idle earnings ("while you were away")
Factory keeps earning while closed; on return a summary waits. Chess equivalent: offline bot games, correspondence moves, clock time accrued while away.

## 20. Status line ranking
`ui::status_slot` ranks four things vying for the idle slot: real message > stuck-machine reason > hint > aside. Only the highest shows.
