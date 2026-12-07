# Chess TUI — Tickets inspired by terminactory

Source studied: https://gitlab.com/snipedbywifi/terminactory (cloned to /tmp/kilo/terminactory). Each ticket references the terminactory pattern it adapts.

---

## T-001 Rebinding keys via controls.json
**Priority:** high  
**Pattern:** `controls.rs` + `controls.json` (terminactory)  
**Description:** Add a `controls.json` (in config dir, e.g. `~/.config/chess/controls.json`) that lets players rebind every action. Load at startup; create with defaults if missing; never crash on a bad file — fall back per-action and print a note. Detect key conflicts between actions and report them. Fixed bindings: Ctrl+C (quit), Ctrl+S (save), number keys (piece selection).  
**Chess actions to bind:** move cursor (arrows/WASD), select square (Enter), promote (q/r/b/n), cycle piece style (`v`), resign (`Ctrl+R`), help (`?`), settings (`g`), undo (`z`), area-select, copy, etc.

---

## T-02 Settings pane via settings.json
**Priority:** high  
**Pattern:** `settings.rs` `Settings` + `ROWS` (terminactory)  
**Description:** Add a persistent `settings.json` with a scrollable settings pane (`g`). Rows cycle values left/right. Presets: `Dense` / `Calm` / `Custom` — changing a bundled field bumps to Custom; switching back to a preset restores its values. Chess settings: piece style (braille/unicode/block/ascii), board colors, clock style, move animation on/off, hint level, small-pane behavior (Auto/Always/Never), square size margin. Unknown fields ignored; bad values fall back individually with a note.

---

## T-03 Scrollable help screen (? key)
**Priority:** medium  
**Pattern:** `app.rs` `help` flag (terminactory)  
**Description:** `?` opens a full-screen, scrollable help screen listing every bound key with its action and current chord (read from controls.json). PgUp/PgDn scroll; any other key closes. Include the piece-style cycle, resign chord, and offline-bot behavior.

---

## T-04 Telegram / agent message system
**Priority:** high  
**Pattern:** `mail.rs` + `Message` + "while you were away" (terminactory)  
**Description:** In-game telegrams (e.g. from an offline bot, or "Opponent resigned", "Draw offered", "Game saved"). Show as a box over the board (small pane) or in the sidebar (full view), style: Sidebar / Note / Ticker (setting). A message log keeps all telegrams; `i` opens log, `n` reads newest, `z`/`Shift+n` dismiss. On return after closing the app, show a "while you were away" summary (moves played, clock time accrued, bot moves made).

---

## T-05 Undo last move (z key)
**Priority:** medium  
**Pattern:** `app.rs` `last_removed` / `last_upgrade` (terminactory)  
**Description:** `z` undoes the last move (session-only, not saved to file). Applies to player moves and offline-bot moves. Restores board, side-to-move, clock, and move history. Show a brief "undone" status line.

---

## T-06 Area / selection tool (c key)
**Priority:** medium  
**Pattern:** `app.rs` `AreaStage` `AreaVerb` (terminactory)  
**Description:** `c` starts an area tool: mark a rectangle on the board with the cursor, then apply a verb — Copy position to clipboard (FEN), Clear/remove selection, or Highlight/flash the squares. Preview line shows what the verb will do before a second key press confirms. Useful for studying positions or sharing a tactic.

---

## T-07 Blueprint / opening library (l key)
**Priority:** low  
**Pattern:** `library.rs` + data dir (terminactory)  
**Description:** A blueprint library for openings/positions: save the current position (FEN + name) to a data folder (`~/.config/chess/library/`), shared across saves. Library pane overlays the board; game keeps running. Entries can be named, picked, deleted (armed → delete confirms). Load an opening into a new game.

---

## T-08 Pause / speed controls (p, ], [)
**Priority:** low  
**Pattern:** `app.rs` `paused` / `speed` (terminactory)  
**Description:** For timed/clocked games: `p` pauses both clocks; `]` / `[` speed up or slow down move animation and increment display. Useful in analysis mode and offline bot games.

---

## T-09 Attack / defense range view (v-style toggle)
**Priority:** medium  
**Pattern:** `app.rs` `power_view` (terminactory)  
**Description:** A toggle that highlights squares attacked by the side to move (or by a selected piece): one color for friendly defense, another for enemy attack. Helps visualize king safety, hanging pieces, and mating nets. Toggle on/off with a key; color per piece type optional.

---

## T-10 In-game opening / rules wiki (b key)
**Priority:** low  
**Pattern:** `termweb` browser + `wiki.rs` (terminactory)  
**Description:** An in-game hypertext wiki: tabs, back/forward, history, bookmarks, search. Pages per piece, per opening (Italian, Sicilian, etc.), per tactic (pin, fork, skewer), plus basic rules. Clickable links, foldable long pages. Read-only reference that doesn't interrupt play.

---

## T-11 Adaptive small-pane / full-pane layout
**Priority:** medium  
**Pattern:** `ui.rs` `SMALL_W`/`SMALL_H`, `small_pane()` (terminactory)  
**Description:** Below a terminal size (e.g. 100×32) drop the sidebar and let the board fill the pane with a one-line ticker and status. Above it, show the sidebar (move list, clock, captured pieces). Setting: Auto / Always / Never. Even "Never" falls back to compact when there's no room to draw at all.

---

## T-12 Idle hints + asides on status line
**Priority:** low  
**Pattern:** `hints.rs` `Hint` / `Aside` + pacing constants (terminactory)  
**Description:** Quiet diagnostics on the idle status line when nothing else is active: "King in center — consider castling", "Knight on rim is dim", "Your queen is en prise". Pacing: hold 20s, show 12s, repeat 180s, max 3 shows/session. Asides: flavor lines ("The Sicilian — sharp and ambitious"). Hints never replace an active message or a check/stalemate notice. Switched off together by a Hints setting.

---

## T-13 Persistent save / load + CLI flags
**Priority:** high  
**Pattern:** `saves.rs` `--saves` / `--new` / `--demo` (terminactory)  
**Description:** Save games to a data dir (`~/.config/chess/saves/`). CLI: `chess --saves` list saves, `chess [n]` open save N, `chess --new` fresh game, `chess --demo` demo position. Ctrl+S saves mid-game. Saves survive uninstall. Auto-save on quit.

---

## T-14 Mouse support
**Priority:** medium  
**Pattern:** crossterm mouse events throughout terminactory (terminactory)  
**Description:** Handle crossterm mouse events: click a square to select/move, click the move list to jump to a position, wheel to scroll the move list or settings pane, double-click to toggle fullscreen (browser/wiki). Graceful fallback when the terminal doesn't support mouse.

---

## T-15 Sidebar move/clock charts (history graph)
**Priority:** low  
**Pattern:** `graph.rs` + `history.rs` sidebar earnings charts (terminactory)  
**Description:** Sidebar bar charts: clock time remaining per side over the game (money analog), or move count per minute. Range pills (seconds/minutes/hours). Scrollable history page of the game: move list with FEN per move, clickable to jump back. Graph gives way first when the sidebar shrinks.

---

## T-16 Slot-based piece/style quick-pick (number keys)
**Priority:** low  
**Pattern:** `app.rs` `slots()` + number keys (terminactory)  
**Description:** Number keys open a quick-pick menu: 1 = piece style cycle, 2 = board color theme, 3 = clock style, etc. Pressing a slot's number again cycles between options in that slot. Price/size/facing analog: show current value and next value on pick.

---

## T-17 Custom piece glyphs (ASCII / Nerd Font / braille)
**Priority:** low  
**Pattern:** `Icons::Ascii` / `Icons::Nerd` + `glyphs.json` (terminactory)  
**Description:** Piece glyph selection: ASCII (`♚♛…`), Nerd Font icons, or the 12×12 Braille Staunton renderer. Plus a `glyphs.json` for per-piece glyph overrides (e.g. use a custom knight). Setting persists in settings.json.

---

## T-18 Schema-tolerant config loading
**Priority:** medium  
**Pattern:** `settings.rs` `load_or_create` field-by-field (terminactory)  
**Description:** Every config field loads independently: one bad value costs only that setting, with a note printed at startup. Unknown fields ignored. Old config files load with defaults for missing fields. Never lets a corrupt config prevent the game from starting.

---

## T-19 Offline bot games / correspondence clock
**Priority:** low  
**Pattern:** idle earning "while you were away" + offline bot (terminactory + existing chess code)  
**Description:** Offline bot matches keep running while the app is closed. On return, show how many bot moves were made, clock time accrued, and the current position. The existing `OfflineBot` + `bot_move_timer_ms` already does the in-session half; persist the bot game in saves and resume the think timer across launches.

---

## T-20 Status-line priority ranking
**Priority:** low  
**Pattern:** `ui::status_slot` four-way ranking (terminactory)  
**Description:** The idle status line has four claimers ranked: real message (check/stalemate/resign) > stuck/bot-thinking reason > hint > aside. Only the highest shows at once. Prevents a hint from hiding "it's your turn" or a bot-thinking notice.
