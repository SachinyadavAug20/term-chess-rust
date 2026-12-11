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
use crate::ui::theme::{BoardPalette, BoardSkin, UiPalette};
use image::DynamicImage;
use image::Rgba;
use image::RgbaImage;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui_image::picker::{Picker, ProtocolType};
use ratatui_image::protocol::kitty::StatefulKitty;
use ratatui_image::protocol::StatefulProtocol;
use ratatui_image::protocol::{ImageSource, StatefulProtocolType};
use ratatui_image::ResizeEncodeRender;
use std::cell::RefCell;

/// Base canvas size in pixels: 8 tiles × 20 px.
const CANVAS: u32 = 160;
/// Pixels per board square.
const TILE: u32 = 20;
/// Sprite size; centred in the tile with a `MARGIN` px gap on all sides.
const SPRITE: u32 = 16;
const MARGIN: u32 = (TILE - SPRITE) / 2;
/// Fixed Kitty image id so the terminal updates the same image in place
/// instead of allocating a new slot on every state change.
const FIXED_KITTY_IMAGE_ID: u32 = 0x54_45_52_4d;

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
/// the board state changes (tracked via a lightweight state key).
pub struct HdBoard {
    picker: Option<Picker>,
    /// Pre-allocated 160×160 canvas reused across composites.
    canvas: RgbaImage,
    /// Cached encoded protocol; rebuilt only when the state key changes.
    protocol: Option<StatefulProtocol>,
    /// Last rendered state key (None until the first render).
    last_key: Option<u64>,
    /// Number of times `composite_into()` was invoked (test observable).
    pub composite_count: u64,
    /// Number of times the protocol was (re)built (test observable).
    pub protocol_build_count: u64,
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
            canvas: RgbaImage::new(CANVAS, CANVAS),
            protocol: None,
            last_key: None,
            composite_count: 0,
            protocol_build_count: 0,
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
    ///
    /// Skips `composite_into()` and the protocol rebuild entirely when the
    /// state key matches the previous render — only the already-encoded
    /// protocol is re-rendered onto the terminal buffer.
    pub fn render(
        &mut self,
        buf: &mut Buffer,
        area: Rect,
        model: &Model,
        _theme: &UiPalette,
        palette: &BoardPalette,
    ) -> bool {
        let flipped = !model.board.orientation_white_bottom;
        let key = state_hash(model, flipped);

        // Fast path: state unchanged — skip compositing AND protocol rebuild.
        if self.last_key == Some(key) {
            if let Some(protocol) = self.protocol.as_mut() {
                protocol.render(area, buf);
                return true;
            }
            return false;
        }

        // Slow path: composite once into the pre-allocated canvas, then build
        // the protocol only if a graphics backend is available.
        self.composite_count += 1;
        composite_into(&mut self.canvas, model, flipped, palette);
        self.last_key = Some(key);

        let Some(picker) = self.picker.as_ref() else {
            return false;
        };
        self.protocol_build_count += 1;
        self.protocol = Some(Self::build_protocol(picker, &self.canvas));

        if let Some(protocol) = self.protocol.as_mut() {
            protocol.render(area, buf);
            true
        } else {
            false
        }
    }

    /// Build the encoded protocol from the 160×160 canvas.
    ///
    /// For Kitty the payload stays at the compact native 160×160 size (the
    /// terminal GPU-upscales it in < 1 ms), uses a fixed image id so the same
    /// image slot is reused across state changes, and `q=2` (built into
    /// ratatui-image's Kitty encoder) suppresses `OK` response spam.
    fn build_protocol(picker: &Picker, canvas: &RgbaImage) -> StatefulProtocol {
        let dyn_img = DynamicImage::ImageRgba8(canvas.clone());
        if picker.protocol_type() == ProtocolType::Kitty {
            let source = ImageSource::new(dyn_img, picker.font_size(), Rgba([0, 0, 0, 0]));
            let is_tmux = std::env::var("TMUX").is_ok();
            let kitty = StatefulKitty::new(FIXED_KITTY_IMAGE_ID, is_tmux);
            StatefulProtocol::new(
                source,
                picker.font_size(),
                StatefulProtocolType::Kitty(kitty),
            )
        } else {
            picker.new_resize_protocol(dyn_img)
        }
    }
}

/// Lightweight FNV-1a key over the board state that affects HD rendering:
/// FEN (pieces, side to move, castling, en-passant), cursor, selected square,
/// last move, legal targets, board skin, orientation, check state, and the
/// active move-flash (slide) frame. Hashing pixels would defeat the purpose,
/// so only the lightweight model state is mixed in.
fn state_hash(model: &Model, flipped: bool) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    let push = |h: &mut u64, b: u8| {
        *h ^= b as u64;
        *h = h.wrapping_mul(0x100000001b3);
    };

    // FEN covers pieces, side to move, castling rights, en-passant.
    for b in model.board.fen.as_bytes() {
        push(&mut h, *b);
    }
    // Cursor square.
    push(&mut h, model.board.cursor_square.0);
    // Selected square (0xFF = none).
    push(
        &mut h,
        model.board.selected_square.map(|s| s.0).unwrap_or(0xFF),
    );
    // Last move from/to (0xFE = none).
    push(
        &mut h,
        model.board.last_move_from.map(|s| s.0).unwrap_or(0xFE),
    );
    push(
        &mut h,
        model.board.last_move_to.map(|s| s.0).unwrap_or(0xFD),
    );
    // Legal targets (derived from selection + position, but hashed directly).
    for sq in &model.board.legal_targets {
        push(&mut h, sq.0);
    }
    // Board skin discriminant (BoardSkin has no repr(u8)).
    push(&mut h, skin_index(model.board.board_skin));
    // Orientation (flipped or not).
    push(&mut h, flipped as u8);
    // Check state.
    push(&mut h, model.board.in_check as u8);
    // Jump labels: mode + stage + piece map + target map.
    push(&mut h, model.board.jump_mode as u8);
    push(&mut h, model.board.jump_stage);
    for (k, sq) in &model.board.jump_piece_map {
        push(&mut h, *k as u8);
        push(&mut h, sq.0);
    }
    push(&mut h, 0xFF); // separator
    for (k, sq) in &model.board.jump_target_map {
        push(&mut h, *k as u8);
        push(&mut h, sq.0);
    }
    push(&mut h, 0xFE); // separator
                        // X-Ray toggle.
    push(&mut h, model.board.show_xray as u8);
    // Prename: from/to squares.
    if let Some(p) = &model.board.queued_premove {
        push(&mut h, p.from.0);
        push(&mut h, p.to.0);
    } else {
        push(&mut h, 0xFF);
        push(&mut h, 0xFF);
    }
    h
}

/// Discriminant for `BoardSkin` (the enum has no `repr(u8)`).
fn skin_index(skin: BoardSkin) -> u8 {
    BoardSkin::ALL.iter().position(|s| *s == skin).unwrap_or(0) as u8
}

/// Composite the full board canvas into a pre-allocated buffer: square fills,
/// interactive states, legal markers, then every piece sprite blitted on top.
fn composite_into(canvas: &mut RgbaImage, model: &Model, flipped: bool, palette: &BoardPalette) {
    let light = Rgba([palette.light.0, palette.light.1, palette.light.2, 0xFF]);
    let dark = Rgba([palette.dark.0, palette.dark.1, palette.dark.2, 0xFF]);

    // Base square fills (checkerboard; a1 is a light square). This covers every
    // pixel of the canvas, so reusing the buffer across composites is safe
    // without an explicit clear pass.
    for file in 0..8u32 {
        for rank in 0..8u32 {
            let (df, dr) = if flipped {
                (7 - file, 7 - rank)
            } else {
                (file, rank)
            };
            let base = if (df + dr) % 2 == 0 { light } else { dark };
            fill_tile(canvas, file, rank, base);
        }
    }

    let last_from = model.board.last_move_from;
    let last_to = model.board.last_move_to;
    let cursor = model.board.cursor_square;
    let selection = model.board.selected_square;
    let legal_targets = &model.board.legal_targets;
    let in_check = model.board.in_check && model.board.game_over.is_none();
    let game_over = model.board.game_over.is_some();

    // Mated king (side to move is mated on checkmate).
    let mated_king = if game_over
        && model
            .board
            .game_over
            .as_ref()
            .map(|g| g.reason.contains("checkmate"))
            .unwrap_or(false)
    {
        king_square(model)
    } else {
        None
    };

    // Last-move tint (subtle).
    for sq in last_from.into_iter().chain(last_to) {
        let (f, r) = square_px(sq, flipped);
        let base = tile_base(sq, flipped);
        fill_tile(canvas, f, r, lighten(base, 40));
    }

    // Hover brighten (+12) under the cursor when not selected.
    if selection != Some(cursor) {
        let (f, r) = square_px(cursor, flipped);
        let base = tile_base(cursor, flipped);
        fill_tile(canvas, f, r, lighten(base, 12));
    }

    // Selected square: warm amber fill.
    if let Some(sq) = selection {
        let (f, r) = square_px(sq, flipped);
        fill_tile(canvas, f, r, Rgba([0xD9, 0x77, 0x06, 0xFF]));
    }

    // Keyboard cursor: bright gold 1 px inner frame. Hidden on Game Over so
    // it never sits arbitrarily on a non-mating square.
    if !game_over {
        let (f, r) = square_px(cursor, flipped);
        frame_tile(canvas, f, r, Rgba([0xEA, 0xB3, 0x08, 0xFF]));
    }

    // On checkmate, tint the mated King's square dark crimson.
    if let Some(king) = mated_king {
        let (f, r) = square_px(king, flipped);
        fill_tile(canvas, f, r, Rgba([0x99, 0x1B, 0x1B, 0xFF]));
    } else if in_check {
        if let Some(king) = king_square(model) {
            let (f, r) = square_px(king, flipped);
            fill_tile(canvas, f, r, Rgba([0xEF, 0x44, 0x44, 0xFF]));
        }
    }

    // Tactical X-Ray: cool cyan/emerald tint when you control more; warm
    // crimson tint when opponent controls more.
    if model.board.show_xray && model.board.game_over.is_none() {
        let engine = Engine::from_fen_or_start(&model.board.fen);
        let my_color = model.board.my_color.unwrap_or(Color::White);
        let opp_color = match my_color {
            Color::White => Color::Black,
            Color::Black => Color::White,
        };
        for sq in (0..64u8).map(Square) {
            let my = engine.control_count(sq, my_color);
            let opp = engine.control_count(sq, opp_color);
            if my == 0 && opp == 0 {
                continue;
            }
            let (f, r) = square_px(sq, flipped);
            let base = tile_base(sq, flipped);
            let tint = match my.cmp(&opp) {
                std::cmp::Ordering::Greater => {
                    // Cool emerald/cyan: +14 G/B lift.
                    Rgba([
                        base[0],
                        (base[1] as u16 + 14).min(255) as u8,
                        (base[2] as u16 + 14).min(255) as u8,
                        0xFF,
                    ])
                }
                std::cmp::Ordering::Less => {
                    // Warm crimson: +18 R lift.
                    Rgba([(base[0] as u16 + 18).min(255) as u8, base[1], base[2], 0xFF])
                }
                std::cmp::Ordering::Equal => base,
            };
            fill_tile(canvas, f, r, tint);
        }
    }

    // Legal move markers: emerald dot on quiet squares; crimson corners on
    // capturable enemy tiles.
    let engine = Engine::from_fen_or_start(&model.board.fen);
    for sq in legal_targets.iter() {
        let (f, r) = square_px(*sq, flipped);
        let occupied = engine.piece_at(*sq).is_some();
        if occupied {
            draw_capture_corners(canvas, f, r, Rgba([0xEF, 0x44, 0x44, 0xFF]));
        } else {
            draw_quiet_dot(canvas, f, r, Rgba([0x22, 0xC5, 0x5E, 0xFF]));
        }
    }

    // Prename highlight: crisp cyan frame around queued from/to squares.
    if let Some(premove) = &model.board.queued_premove {
        for sq in [premove.from, premove.to] {
            let (f, r) = square_px(sq, flipped);
            frame_tile(canvas, f, r, Rgba([0x06, 0xB6, 0xD4, 0xFF]));
        }
    }

    // Pieces (blitted last so they sit on top of highlights/markers).
    let board = model.board.board();
    for sq in (0..64u8).map(Square) {
        let Some(piece) = board.piece_at(sq) else {
            continue;
        };
        let side = if piece.color == Color::White {
            Side::White
        } else {
            Side::Black
        };
        let sprite = sprite_for(piece.kind);
        let (f, r) = square_px(sq, flipped);
        let ox = f * TILE + MARGIN;
        let oy = r * TILE + MARGIN;
        blit(canvas, sprite, ox, oy, side);
    }

    // Jump-label keycap badges: 7x7 pixel-art keycap (dark outline #0B0C11,
    // bright amber fill #F59E0B, crisp pixel letter) in the top-left corner
    // of each labeled 20x20 tile. Blitted after pieces so they sit on top.
    if model.board.jump_mode {
        let keycap_label = |key: char| {
            let mut pixels = [[false; 7]; 7];
            // Dark outline.
            for x in 0..7 {
                pixels[0][x] = true;
                pixels[6][x] = true;
                pixels[x][0] = true;
                pixels[x][6] = true;
            }
            // Crisp pixel letter (5x5 font, simplified).
            let letter_px = match key {
                'a' => [
                    [0, 1, 1, 1, 0],
                    [1, 0, 0, 0, 1],
                    [1, 1, 1, 1, 1],
                    [1, 0, 0, 0, 1],
                    [1, 0, 0, 0, 1],
                ],
                's' => [
                    [0, 1, 1, 1, 1],
                    [1, 0, 0, 0, 0],
                    [0, 1, 1, 1, 0],
                    [0, 0, 0, 0, 1],
                    [1, 1, 1, 1, 0],
                ],
                'd' => [
                    [1, 1, 1, 1, 0],
                    [1, 0, 0, 0, 1],
                    [1, 0, 0, 0, 1],
                    [1, 0, 0, 0, 1],
                    [0, 1, 1, 1, 0],
                ],
                'f' => [
                    [1, 1, 1, 1, 1],
                    [1, 0, 0, 0, 0],
                    [1, 1, 1, 1, 0],
                    [1, 0, 0, 0, 0],
                    [1, 0, 0, 0, 0],
                ],
                'j' => [
                    [0, 0, 0, 0, 1],
                    [0, 0, 0, 0, 1],
                    [0, 0, 0, 0, 1],
                    [1, 0, 0, 0, 1],
                    [0, 1, 1, 1, 0],
                ],
                'k' => [
                    [1, 0, 0, 0, 1],
                    [1, 0, 0, 1, 0],
                    [1, 0, 1, 0, 0],
                    [1, 0, 0, 1, 0],
                    [1, 0, 0, 0, 1],
                ],
                'l' => [
                    [1, 0, 0, 0, 0],
                    [1, 0, 0, 0, 0],
                    [1, 0, 0, 0, 0],
                    [1, 0, 0, 0, 0],
                    [1, 1, 1, 1, 1],
                ],
                'g' => [
                    [0, 1, 1, 1, 1],
                    [1, 0, 0, 0, 0],
                    [1, 0, 1, 1, 1],
                    [1, 0, 0, 0, 1],
                    [0, 1, 1, 1, 0],
                ],
                'h' => [
                    [1, 0, 0, 0, 1],
                    [1, 0, 0, 0, 1],
                    [1, 1, 1, 1, 1],
                    [1, 0, 0, 0, 1],
                    [1, 0, 0, 0, 1],
                ],
                'w' => [
                    [1, 0, 0, 0, 1],
                    [1, 0, 0, 0, 1],
                    [1, 0, 1, 0, 1],
                    [1, 0, 1, 0, 1],
                    [1, 1, 1, 1, 1],
                ],
                'e' => [
                    [1, 1, 1, 1, 1],
                    [1, 0, 0, 0, 0],
                    [1, 1, 1, 1, 0],
                    [1, 0, 0, 0, 0],
                    [1, 1, 1, 1, 1],
                ],
                'r' => [
                    [1, 1, 1, 1, 0],
                    [1, 0, 0, 0, 1],
                    [1, 1, 1, 1, 0],
                    [1, 0, 0, 1, 0],
                    [1, 0, 0, 0, 1],
                ],
                'u' => [
                    [1, 0, 0, 0, 1],
                    [1, 0, 0, 0, 1],
                    [1, 0, 0, 0, 1],
                    [1, 0, 0, 0, 1],
                    [0, 1, 1, 1, 0],
                ],
                'i' => [
                    [1, 1, 1, 1, 1],
                    [0, 0, 1, 0, 0],
                    [0, 0, 1, 0, 0],
                    [0, 0, 1, 0, 0],
                    [1, 1, 1, 1, 1],
                ],
                'o' => [
                    [0, 1, 1, 1, 0],
                    [1, 0, 0, 0, 1],
                    [1, 0, 0, 0, 1],
                    [1, 0, 0, 0, 1],
                    [0, 1, 1, 1, 0],
                ],
                'p' => [
                    [1, 1, 1, 1, 0],
                    [1, 0, 0, 0, 1],
                    [1, 1, 1, 1, 0],
                    [1, 0, 0, 0, 0],
                    [1, 0, 0, 0, 0],
                ],
                'z' => [
                    [1, 1, 1, 1, 1],
                    [0, 0, 0, 0, 1],
                    [0, 0, 1, 1, 0],
                    [1, 0, 0, 0, 0],
                    [1, 1, 1, 1, 1],
                ],
                'x' => [
                    [1, 0, 0, 0, 1],
                    [0, 1, 0, 1, 0],
                    [0, 0, 1, 0, 0],
                    [0, 1, 0, 1, 0],
                    [1, 0, 0, 0, 1],
                ],
                'c' => [
                    [0, 1, 1, 1, 0],
                    [1, 0, 0, 0, 0],
                    [1, 0, 0, 0, 0],
                    [1, 0, 0, 0, 0],
                    [0, 1, 1, 1, 0],
                ],
                'v' => [
                    [1, 0, 0, 0, 1],
                    [1, 0, 0, 0, 1],
                    [1, 0, 0, 0, 1],
                    [0, 1, 0, 1, 0],
                    [0, 0, 1, 0, 0],
                ],
                'b' => [
                    [1, 1, 1, 1, 0],
                    [1, 0, 0, 0, 1],
                    [1, 1, 1, 1, 0],
                    [1, 0, 0, 0, 1],
                    [1, 1, 1, 1, 0],
                ],
                'n' => [
                    [1, 0, 0, 0, 1],
                    [1, 1, 0, 0, 1],
                    [1, 0, 1, 0, 1],
                    [1, 0, 0, 1, 1],
                    [1, 0, 0, 0, 1],
                ],
                'm' => [
                    [1, 0, 0, 0, 1],
                    [1, 1, 0, 1, 1],
                    [1, 0, 1, 0, 1],
                    [1, 0, 0, 0, 1],
                    [1, 0, 0, 0, 1],
                ],
                'q' => [
                    [0, 1, 1, 1, 1],
                    [1, 0, 0, 0, 1],
                    [1, 0, 0, 0, 1],
                    [1, 0, 0, 1, 1],
                    [0, 1, 1, 1, 1],
                ],
                't' => [
                    [1, 1, 1, 1, 1],
                    [0, 0, 1, 0, 0],
                    [0, 0, 1, 0, 0],
                    [0, 0, 1, 0, 0],
                    [0, 0, 1, 0, 0],
                ],
                'y' => [
                    [1, 0, 0, 0, 1],
                    [1, 0, 0, 0, 1],
                    [0, 1, 1, 1, 0],
                    [0, 0, 1, 0, 0],
                    [0, 0, 1, 0, 0],
                ],
                _ => [
                    [0, 0, 0, 0, 0],
                    [0, 0, 0, 0, 0],
                    [0, 0, 0, 0, 0],
                    [0, 0, 0, 0, 0],
                    [0, 0, 0, 0, 0],
                ],
            };
            for (dy, row) in letter_px.iter().enumerate() {
                for (dx, &on) in row.iter().enumerate() {
                    if on != 0 {
                        pixels[1 + dy][1 + dx] = true;
                    }
                }
            }
            pixels
        };

        let labels: Vec<(Square, char)> = match model.board.jump_stage {
            0 => model
                .board
                .jump_piece_map
                .iter()
                .map(|(k, s)| (*s, *k))
                .collect(),
            1 => model
                .board
                .jump_target_map
                .iter()
                .map(|(k, s)| (*s, *k))
                .collect(),
            _ => Vec::new(),
        };

        for (sq, key) in labels {
            let (f, r) = square_px(sq, flipped);
            let ox = f * TILE;
            let oy = r * TILE;
            let pixels = keycap_label(key);
            for py in 0..7u32 {
                for px in 0..7u32 {
                    let color = if pixels[py as usize][px as usize] {
                        Rgba([0xF5, 0x9E, 0x0B, 0xFF]) // amber fill
                    } else {
                        Rgba([0x0B, 0x0C, 0x11, 0xFF]) // dark outline
                    };
                    canvas.put_pixel(ox + px, oy + py, color);
                }
            }
        }
    }
}

/// Composite the full board canvas into a freshly allocated `RgbaImage`.
/// Kept for callers/tests that need an owned image; `render` reuses the
/// pre-allocated buffer via `composite_into` instead.
#[allow(dead_code)]
fn composite(model: &Model, flipped: bool, palette: &BoardPalette) -> RgbaImage {
    let mut canvas = RgbaImage::new(CANVAS, CANVAS);
    composite_into(&mut canvas, model, flipped, palette);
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

    #[test]
    fn hd_cache_skips_recomposite_on_unchanged_state() {
        use crate::config::{ColorChoice, Config, PieceStyle, UrlSource};

        let config = Config {
            server_url: "ws://127.0.0.1:8080/ws".into(),
            username: "t".into(),
            url_source: UrlSource::Default,
            ascii: false,
            color: ColorChoice::Always,
            piece_style: PieceStyle::Pixel,
            version: "t".into(),
            manual_connect: false,
            offline: true,
            reduced_motion: false,
            engine: None,
        };
        let mut model = Model::new(config);
        model.board.my_color = Some(crate::chess::board::Color::White);
        model.board.side_to_move = crate::chess::board::Color::White;
        model.board.fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".to_string();
        let palette = model.board.board_skin.palette();

        // `from_fontsize` does not query the terminal, so it is safe to use in
        // tests and yields a real (half-block) picker/protocol.
        let picker = Picker::from_fontsize((10, 20));
        let mut board = HdBoard {
            picker: Some(picker),
            canvas: RgbaImage::new(CANVAS, CANVAS),
            protocol: None,
            last_key: None,
            composite_count: 0,
            protocol_build_count: 0,
        };
        let mut buf = Buffer::empty(Rect {
            x: 0,
            y: 0,
            width: 80,
            height: 40,
        });
        let area = Rect {
            x: 0,
            y: 0,
            width: 40,
            height: 40,
        };

        // First render composites once and builds the protocol once.
        let _ = board.render(&mut buf, area, &model, &UiPalette::color(), &palette);
        assert_eq!(board.composite_count, 1, "first render composites once");
        assert_eq!(
            board.protocol_build_count, 1,
            "first render builds the protocol once"
        );

        // 50 more renders with unchanged state → zero new composites/builds.
        for _ in 0..50 {
            let _ = board.render(&mut buf, area, &model, &UiPalette::color(), &palette);
        }
        assert_eq!(
            board.composite_count, 1,
            "composite should not be re-invoked when state is unchanged"
        );
        assert_eq!(
            board.protocol_build_count, 1,
            "protocol should not be rebuilt when state is unchanged"
        );
    }

    #[test]
    fn hd_cache_recomposites_when_state_changes() {
        use crate::config::{ColorChoice, Config, PieceStyle, UrlSource};

        let config = Config {
            server_url: "ws://127.0.0.1:8080/ws".into(),
            username: "t".into(),
            url_source: UrlSource::Default,
            ascii: false,
            color: ColorChoice::Always,
            piece_style: PieceStyle::Pixel,
            version: "t".into(),
            manual_connect: false,
            offline: true,
            reduced_motion: false,
            engine: None,
        };
        let mut model = Model::new(config);
        model.board.my_color = Some(crate::chess::board::Color::White);
        model.board.side_to_move = crate::chess::board::Color::White;
        model.board.fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".to_string();
        let palette = model.board.board_skin.palette();

        let picker = Picker::from_fontsize((10, 20));
        let mut board = HdBoard {
            picker: Some(picker),
            canvas: RgbaImage::new(CANVAS, CANVAS),
            protocol: None,
            last_key: None,
            composite_count: 0,
            protocol_build_count: 0,
        };
        let mut buf = Buffer::empty(Rect {
            x: 0,
            y: 0,
            width: 80,
            height: 40,
        });
        let area = Rect {
            x: 0,
            y: 0,
            width: 40,
            height: 40,
        };

        let _ = board.render(&mut buf, area, &model, &UiPalette::color(), &palette);
        let after_first = board.composite_count;

        // Moving the cursor changes the state key → a new composite + build.
        model.board.cursor_square = Square::from_alg("e4").unwrap();
        let _ = board.render(&mut buf, area, &model, &UiPalette::color(), &palette);
        assert!(
            board.composite_count > after_first,
            "cursor move should trigger a recomposite"
        );
    }

    #[test]
    fn hd_cursor_updates_complete_under_50ms() {
        use crate::config::{ColorChoice, Config, PieceStyle, UrlSource};
        use std::time::Instant;

        let config = Config {
            server_url: "ws://127.0.0.1:8080/ws".into(),
            username: "t".into(),
            url_source: UrlSource::Default,
            ascii: false,
            color: ColorChoice::Always,
            piece_style: PieceStyle::Pixel,
            version: "t".into(),
            manual_connect: false,
            offline: true,
            reduced_motion: false,
            engine: None,
        };
        let mut model = Model::new(config);
        model.board.my_color = Some(crate::chess::board::Color::White);
        model.board.side_to_move = crate::chess::board::Color::White;
        model.board.fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".to_string();
        let palette = model.board.board_skin.palette();

        let mut board = HdBoard::new();
        let mut buf = Buffer::empty(Rect {
            x: 0,
            y: 0,
            width: 80,
            height: 40,
        });
        let area = Rect {
            x: 0,
            y: 0,
            width: 40,
            height: 40,
        };

        let start = Instant::now();
        for i in 0..100u8 {
            model.board.cursor_square = Square(i % 64);
            let _ = board.render(&mut buf, area, &model, &UiPalette::color(), &palette);
        }
        let elapsed = start.elapsed();

        // 100 cursor updates must complete well under the frame budget even
        // in debug builds (release is ~10× faster).
        let limit_ms = if cfg!(debug_assertions) { 500 } else { 50 };
        assert!(
            elapsed.as_millis() < limit_ms,
            "100 cursor updates took {} ms, expected < {} ms",
            elapsed.as_millis(),
            limit_ms
        );
    }

    #[test]
    fn game_over_hides_cursor_and_tints_mated_king() {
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
        model.board.side_to_move = Color::Black;
        model.board.fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".to_string();
        model.board.game_over = Some(crate::model::GameOverModel {
            result: "black_win".into(),
            reason: "checkmate".into(),
            final_move: Some("Qg5#".into()),
        });
        let palette = model.board.board_skin.palette();
        let canvas = composite(&model, false, &palette);

        // Mated king (e8, Black's king on startpos with side_to_move=Black)
        // tinted dark crimson.
        let king_sq = crate::chess::board::Square(4 + 7 * 8); // e8
        let (kf, kr) = square_px(king_sq, false);
        let mut crimson = false;
        for y in kr * TILE..kr * TILE + TILE {
            for x in kf * TILE..kf * TILE + TILE {
                if *canvas.get_pixel(x, y) == Rgba([0x99, 0x1B, 0x1B, 0xFF]) {
                    crimson = true;
                }
            }
        }
        assert!(crimson, "mated king tile not tinted crimson");

        // Yellow interactive cursor must not be painted on game over.
        let mut yellow = false;
        for y in 0..CANVAS {
            for x in 0..CANVAS {
                if *canvas.get_pixel(x, y) == Rgba([0xEA, 0xB3, 0x08, 0xFF]) {
                    yellow = true;
                }
            }
        }
        assert!(!yellow, "yellow cursor painted on game over");
    }
}
