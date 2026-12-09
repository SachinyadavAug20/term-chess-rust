//! HD `16×16` pixel-art board renderer via `ratatui-image`.
//!
//! Composites the whole 8×8 board into a single `160×160` `RgbaImage`
//! (20×20 pixels per square, 16×16 sprite centred with a 2 px margin) and
//! scales it with strict nearest-neighbour so pixel-art edges stay razor
//! sharp on Kitty/Ghostty/WezTerm (Kitty graphics), Windows Terminal/foot
//! (Sixel) and macOS iTerm2. Falls back to the pure-text half-block
//! renderer when no graphics protocol is available or colour is disabled.

use crate::chess::board::{Color, PieceKind, Square};
use crate::chess::engine::Engine;
use crate::model::Model;
use crate::ui::sprites_16::{BISHOP_16, KING_16, KNIGHT_16, PAWN_16, QUEEN_16, ROOK_16};
use crate::ui::theme::{BoardPalette, UiPalette};
use image::Rgba;
use image::RgbaImage;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui_image::picker::Picker;
use ratatui_image::protocol::StatefulProtocol;
use ratatui_image::ResizeEncodeRender;
use std::cell::RefCell;

/// Base canvas size in pixels: 8 tiles × 20 px.
const CANVAS: u32 = 160;
/// Pixels per board square.
const TILE: u32 = 20;
/// Sprite size; centred in the tile with a `MARGIN` px gap on all sides.
const SPRITE: u32 = 16;
const MARGIN: u32 = (TILE - SPRITE) / 2;

thread_local! {
    /// Persists the graphics `Picker` and cached `StatefulProtocol` across
    /// frames so idle frames cost zero CPU.
    pub static HD_BOARD: RefCell<HdBoard> = RefCell::new(HdBoard::new());
}

/// 4-tone palettes (unchanged from the half-block renderer).
#[derive(Clone, Copy)]
enum Side {
    White,
    Black,
}

impl Side {
    fn outline(self) -> Rgba<u8> {
        match self {
            Side::White => Rgba([0x1E, 0x19, 0x16, 0xFF]),
            Side::Black => Rgba([0x0B, 0x0C, 0x11, 0xFF]),
        }
    }
    fn highlight(self) -> Rgba<u8> {
        match self {
            Side::White => Rgba([0xFF, 0xFF, 0xFF, 0xFF]),
            Side::Black => Rgba([0x7A, 0x82, 0xA0, 0xFF]),
        }
    }
    fn midtone(self) -> Rgba<u8> {
        match self {
            Side::White => Rgba([0xF5, 0xE6, 0xC8, 0xFF]),
            Side::Black => Rgba([0x3D, 0x42, 0x5A, 0xFF]),
        }
    }
    fn shadow(self) -> Rgba<u8> {
        match self {
            Side::White => Rgba([0xC8, 0xA8, 0x76, 0xFF]),
            Side::Black => Rgba([0x23, 0x26, 0x38, 0xFF]),
        }
    }
}

/// Owns the terminal graphics `Picker`. Re-queries the protocol only when
/// the composed canvas changes.
pub struct HdBoard {
    picker: Option<Picker>,
    protocol: Option<StatefulProtocol>,
    last_hash: u64,
}

impl Default for HdBoard {
    fn default() -> Self {
        Self::new()
    }
}

impl HdBoard {
    pub fn new() -> Self {
        let picker = Picker::from_query_stdio().ok();
        Self {
            picker,
            protocol: None,
            last_hash: 0,
        }
    }

    /// Whether a terminal graphics protocol was detected.
    pub fn available() -> bool {
        HD_BOARD.with(|cell| cell.borrow().picker.is_some())
    }

    /// Render the board interior (squares + pieces + highlights) into
    /// `area` (the 8×8 grid cell rect). Returns `true` when the image was
    /// drawn (protocol available); `false` when no graphics protocol exists
    /// and the caller should fall back to half-block rendering.
    pub fn render(
        &mut self,
        buf: &mut Buffer,
        area: Rect,
        model: &Model,
        _theme: &UiPalette,
        palette: &BoardPalette,
    ) -> bool {
        let flipped = !model.board.orientation_white_bottom;
        let canvas = composite(model, flipped, palette);
        let hash = canvas_hash(&canvas);

        if self.protocol.is_none() || self.last_hash != hash {
            self.last_hash = hash;
            let dyn_img = image::DynamicImage::ImageRgba8(canvas);
            self.protocol = self.picker.as_ref().map(|p| p.new_resize_protocol(dyn_img));
        }

        if let Some(protocol) = self.protocol.as_mut() {
            protocol.render(area, buf);
            true
        } else {
            false
        }
    }
}

fn canvas_hash(canvas: &RgbaImage) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for pixel in canvas.pixels() {
        let [r, g, b, _] = pixel.0;
        h ^= r as u64;
        h = h.wrapping_mul(0x100000001b3);
        h ^= g as u64;
        h = h.wrapping_mul(0x100000001b3);
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Composite the full board canvas: square fills, interactive states, legal
/// markers, then every piece sprite blitted on top.
fn composite(model: &Model, flipped: bool, palette: &BoardPalette) -> RgbaImage {
    let mut canvas = RgbaImage::new(CANVAS, CANVAS);

    let light = Rgba([palette.light.0, palette.light.1, palette.light.2, 0xFF]);
    let dark = Rgba([palette.dark.0, palette.dark.1, palette.dark.2, 0xFF]);

    // Base square fills (checkerboard; a1 is a light square).
    for file in 0..8u32 {
        for rank in 0..8u32 {
            let (df, dr) = if flipped {
                (7 - file, 7 - rank)
            } else {
                (file, rank)
            };
            let base = if (df + dr) % 2 == 0 { light } else { dark };
            fill_tile(&mut canvas, file, rank, base);
        }
    }

    let last_from = model.board.last_move_from;
    let last_to = model.board.last_move_to;
    let cursor = model.board.cursor_square;
    let selection = model.board.selected_square;
    let legal_targets = &model.board.legal_targets;
    let in_check = model.board.in_check;

    // Last-move tint (subtle).
    for sq in last_from.into_iter().chain(last_to) {
        let (f, r) = square_px(sq, flipped);
        let base = tile_base(sq, flipped);
        fill_tile(&mut canvas, f, r, lighten(base, 40));
    }

    // Hover brighten (+12) under the cursor when not selected.
    if selection != Some(cursor) {
        let (f, r) = square_px(cursor, flipped);
        let base = tile_base(cursor, flipped);
        fill_tile(&mut canvas, f, r, lighten(base, 12));
    }

    // Selected square: warm amber fill.
    if let Some(sq) = selection {
        let (f, r) = square_px(sq, flipped);
        fill_tile(&mut canvas, f, r, Rgba([0xD9, 0x77, 0x06, 0xFF]));
    }

    // Keyboard cursor: bright gold 1 px inner frame.
    let (f, r) = square_px(cursor, flipped);
    frame_tile(&mut canvas, f, r, Rgba([0xEA, 0xB3, 0x08, 0xFF]));

    // Checked king: crimson radial tint.
    if in_check {
        if let Some(king) = king_square(model) {
            let (f, r) = square_px(king, flipped);
            fill_tile(&mut canvas, f, r, Rgba([0xEF, 0x44, 0x44, 0xFF]));
        }
    }

    // Legal move markers: emerald dot on quiet squares; crimson corners on
    // capturable enemy tiles.
    let engine = Engine::from_fen_or_start(&model.board.fen);
    for sq in legal_targets.iter() {
        let (f, r) = square_px(*sq, flipped);
        let occupied = engine.piece_at(*sq).is_some();
        if occupied {
            draw_capture_corners(&mut canvas, f, r, Rgba([0xEF, 0x44, 0x44, 0xFF]));
        } else {
            draw_quiet_dot(&mut canvas, f, r, Rgba([0x22, 0xC5, 0x5E, 0xFF]));
        }
    }

    // Pieces (blitted last so they sit on top of highlights/markers).
    let board = model.board.board();
    for sq in (0..64u8).map(Square) {
        let Some(piece) = board.piece_at(sq) else {
            continue;
        };
        // Skip the piece being slid during an active move animation so the
        // animation layer can draw it at its interpolated position.
        if Some(sq) == model.board.move_flash_from
            && model
                .board
                .move_flash_at
                .map(|t| t.elapsed().as_millis() < 180)
                .unwrap_or(false)
        {
            continue;
        }
        let side = if piece.color == Color::White {
            Side::White
        } else {
            Side::Black
        };
        let sprite = sprite_for(piece.kind);
        let (f, r) = square_px(sq, flipped);
        let ox = f * TILE + MARGIN;
        let oy = r * TILE + MARGIN;
        blit(&mut canvas, sprite, ox, oy, side);
    }

    canvas
}

/// Tile index (file, rank) for a square on the 160×160 canvas. Callers pass
/// the result straight to `fill_tile`/`frame_tile`/`blit`, which scale by
/// `TILE` internally — so this must NOT return pixel coordinates.
fn square_px(sq: Square, flipped: bool) -> (u32, u32) {
    let file = sq.file() as u32;
    let rank = sq.rank() as u32;
    if flipped {
        (7 - file, 7 - rank)
    } else {
        (file, rank)
    }
}

/// Base checkerboard colour of a square (a1 light).
fn tile_base(sq: Square, flipped: bool) -> Rgba<u8> {
    let (f, r) = (sq.file() as u32, sq.rank() as u32);
    let (df, dr) = if flipped { (7 - f, 7 - r) } else { (f, r) };
    if (df + dr) % 2 == 0 {
        Rgba([0xD2, 0xBC, 0x96, 0xFF])
    } else {
        Rgba([0x4E, 0x6E, 0x4A, 0xFF])
    }
}

fn fill_tile(canvas: &mut RgbaImage, file: u32, rank: u32, color: Rgba<u8>) {
    let ox = file * TILE;
    let oy = rank * TILE;
    for y in oy..oy + TILE {
        for x in ox..ox + TILE {
            canvas.put_pixel(x, y, color);
        }
    }
}

fn frame_tile(canvas: &mut RgbaImage, file: u32, rank: u32, color: Rgba<u8>) {
    let ox = file * TILE;
    let oy = rank * TILE;
    let last = TILE - 1;
    for x in ox..ox + TILE {
        canvas.put_pixel(x, oy, color);
        canvas.put_pixel(x, oy + last, color);
    }
    for y in oy..oy + TILE {
        canvas.put_pixel(ox, y, color);
        canvas.put_pixel(ox + last, y, color);
    }
}

fn lighten(color: Rgba<u8>, amt: u8) -> Rgba<u8> {
    let lift = |c: u8| (c as u16 + amt as u16).min(255) as u8;
    Rgba([lift(color[0]), lift(color[1]), lift(color[2]), 0xFF])
}

fn blit(canvas: &mut RgbaImage, sprite: &[&str; 16], ox: u32, oy: u32, side: Side) {
    for (ry, row) in sprite.iter().enumerate() {
        if row.len() != SPRITE as usize {
            continue;
        }
        for (rx, ch) in row.chars().enumerate() {
            let color = match ch {
                'O' => side.outline(),
                'H' => side.highlight(),
                'M' => side.midtone(),
                'S' => side.shadow(),
                '.' => continue,
                _ => continue,
            };
            canvas.put_pixel(ox + rx as u32, oy + ry as u32, color);
        }
    }
}

fn draw_quiet_dot(canvas: &mut RgbaImage, file: u32, rank: u32, color: Rgba<u8>) {
    let ox = file * TILE + TILE / 2 - 2;
    let oy = rank * TILE + TILE / 2 - 2;
    for y in oy..oy + 4 {
        for x in ox..ox + 4 {
            if x < file * TILE + TILE && y < rank * TILE + TILE {
                canvas.put_pixel(x, y, color);
            }
        }
    }
}

fn draw_capture_corners(canvas: &mut RgbaImage, file: u32, rank: u32, color: Rgba<u8>) {
    let ox = file * TILE;
    let oy = rank * TILE;
    let w = TILE - 1;
    let corner = 4;
    for i in 0..corner {
        canvas.put_pixel(ox + i, oy + i, color);
        canvas.put_pixel(ox + w - i, oy + i, color);
        canvas.put_pixel(ox + i, oy + w - i, color);
        canvas.put_pixel(ox + w - i, oy + w - i, color);
    }
}

fn king_square(model: &Model) -> Option<Square> {
    Engine::from_fen_or_start(&model.board.fen).king_square(model.board.side_to_move)
}

fn sprite_for(kind: PieceKind) -> &'static [&'static str; 16] {
    match kind {
        PieceKind::King => &KING_16,
        PieceKind::Queen => &QUEEN_16,
        PieceKind::Rook => &ROOK_16,
        PieceKind::Bishop => &BISHOP_16,
        PieceKind::Knight => &KNIGHT_16,
        PieceKind::Pawn => &PAWN_16,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_model() -> Model {
        let config = crate::config::Config {
            server_url: "ws://127.0.0.1:8080/ws".into(),
            username: String::new(),
            url_source: crate::config::UrlSource::Default,
            ascii: false,
            color: crate::config::ColorChoice::Always,
            piece_style: crate::config::PieceStyle::Pixel,
            version: "0.1.0".into(),
            manual_connect: false,
            offline: true,
            reduced_motion: false,
            engine: None,
        };
        let mut model = Model::new(config);
        model.board.my_color = Some(Color::White);
        model.board.side_to_move = Color::White;
        model.board.fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".to_string();
        model
    }

    #[test]
    fn canvas_is_160x160_and_only_square_colours_on_empty_tiles() {
        let model = base_model();
        let palette = model.board.board_skin.palette();
        let canvas = composite(&model, false, &palette);
        assert_eq!(canvas.width(), CANVAS);
        assert_eq!(canvas.height(), CANVAS);
        for rank in 2..=5u32 {
            for file in 0..8u32 {
                let (ox, oy) = (file * TILE, rank * TILE);
                for y in oy..oy + TILE {
                    for x in ox..ox + TILE {
                        let px = canvas.get_pixel(x, y);
                        let base = tile_base(Square((rank * 8 + file) as u8), false);
                        assert_eq!(*px, base, "empty tile polluted at ({x},{y})");
                    }
                }
            }
        }
    }

    #[test]
    fn occupied_starting_tiles_contain_all_four_tones() {
        let model = base_model();
        let palette = model.board.board_skin.palette();
        let canvas = composite(&model, false, &palette);
        let e1 = Square::from_alg("e1").unwrap(); // white king
        let b8 = Square::from_alg("b8").unwrap(); // black knight
        for sq in [e1, b8] {
            let (ox, oy) = square_px(sq, false);
            let mut tones = [false; 4];
            for y in oy..oy + SPRITE {
                for x in ox..ox + SPRITE {
                    let px = canvas.get_pixel(x, y);
                    if *px == Side::White.outline() || *px == Side::Black.outline() {
                        tones[0] = true;
                    } else if *px == Side::White.highlight() || *px == Side::Black.highlight() {
                        tones[1] = true;
                    } else if *px == Side::White.midtone() || *px == Side::Black.midtone() {
                        tones[2] = true;
                    } else if *px == Side::White.shadow() || *px == Side::Black.shadow() {
                        tones[3] = true;
                    }
                }
            }
            assert!(
                tones.iter().all(|&t| t),
                "sprite {sq:?} missing tones: {tones:?}"
            );
        }
    }

    #[test]
    fn sprites_have_exact_dimensions_and_valid_palette() {
        let sprites: [&[&str; 16]; 6] = [
            &KING_16, &QUEEN_16, &ROOK_16, &BISHOP_16, &KNIGHT_16, &PAWN_16,
        ];
        for sprite in sprites {
            assert_eq!(sprite.len(), 16);
            for row in sprite.iter() {
                assert_eq!(row.len(), 16, "row {row:?} not 16 wide");
                assert!(row
                    .chars()
                    .all(|c| matches!(c, '.' | 'O' | 'H' | 'M' | 'S')));
            }
        }
        let pawn_rows = PAWN_16
            .iter()
            .filter(|r| r.chars().any(|c| c != '.'))
            .count();
        let king_rows = KING_16
            .iter()
            .filter(|r| r.chars().any(|c| c != '.'))
            .count();
        assert!(pawn_rows < king_rows);
        let pawn_w = PAWN_16
            .iter()
            .map(|r| r.chars().position(|c| c != '.').unwrap_or(0))
            .max()
            .unwrap_or(0);
        let king_w = KING_16
            .iter()
            .map(|r| r.chars().position(|c| c != '.').unwrap_or(0))
            .max()
            .unwrap_or(0);
        assert!(pawn_w < king_w);
    }
}
