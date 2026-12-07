# Plan 017 — Custom piece glyphs (ASCII / Nerd Font / braille)

## Terminactory pattern
`terminactory/src/settings.rs` `Icons::Ascii` / `Icons::Nerd` + `~/.terminactory/glyphs.json` per-glyph overrides.

## Current chess state
`PieceStyle::Braille/Unicode/Block/Ascii` with hardcoded white/black colors. No Nerd Font support, no per-piece glyph overrides, no glyphs.json.

## Proposed transformation
Extend piece rendering system:
- Add `GlyphSet` enum: `Braille`, `Unicode`, `Block`, `Ascii`, `NerdFont`, `Custom`.
- `~/.config/termchess/glyphs.json`: per-piece glyph override (e.g. `"knight": "♞"` or `"knight": "n"`).
- Nerd Font: use chess piece icons where available (needs a Nerd Font in terminal); fall back to Unicode.
- Setting persists in settings.json (Plan 002); selectable via slot 1 (Plan 016) or `v` cycle.
- Piece colors respect `NO_COLOR` / `ColorChoice` (already done in pieces.rs).

## Files
- `client/src/ui/glyphs.rs` (new — glyph set + glyphs.json loading)
- `client/src/ui/pieces.rs` (add NerdFont/Custom variants; load overrides)
- `client/src/settings.rs` (add `glyph_set` field)
- `client/src/model.rs` (already has piece_style; keep or merge)
- `client/src/ui/mod.rs` (register glyphs module)

## Tests
- `glyphs_json_round_trip`
- `nerd_font_falls_back_to_unicode`
- `per_piece_override_applied`
- `glyph_set_persists_in_settings`

## Acceptance
- `cargo test --lib` passes; glyphs.json overrides load; Nerd Font falls back gracefully; selection persists.
