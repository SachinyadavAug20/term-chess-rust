//! Board widget: high-contrast chessboard with coordinates, legal-move dots,
//! check highlight, last-move tint, and half-block / HD pixel-art pieces.
//! Board colours come from the active skin.
//!
//! Render-only: never mutates `Model`.

use crate::chess::board::{Color, Piece, Square};
use crate::chess::engine::Engine;
use crate::chess::san::{ghost_squares, san_prefix_matches};
use crate::config::PieceStyle;
use crate::model::Model;
use crate::ui::hd_board::HD_BOARD;
use crate::ui::pieces::{render_fallback_glyph, render_piece_to_square};
use crate::ui::theme::{BoardPalette, Role, UiPalette};
use ratatui::buffer::Buffer;
use ratatui::layout::{Alignment, Rect};
use ratatui::style::{Color as RtColor, Modifier};
use ratatui::text::{Line, Span};
use ratatui::widgets::block::{Position, Title};
use ratatui::widgets::{Block, BorderType, Borders, Paragraph, Widget};

const BOARD_SIZE: u8 = 8;

/// Cell geometry for one board square.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellGeom {
    pub cell_w: u16,
    pub cell_h: u16,
}

/// Resolved board geometry within a panel.
#[derive(Debug, Clone, Copy)]
pub struct BoardGeometry {
    pub board_x: u16,
    pub board_y: u16,
    pub board_w: u16,
    pub board_h: u16,
    pub cell_w: u16,
    pub cell_h: u16,
    pub flipped: bool,
}

/// Choose the largest geometry that fits, prioritising detailed pixel-art
/// tiles at large sizes and falling back to centred Unicode glyphs on very
/// small terminals. Cell geometry is always visually square (2:1 col:row).
fn pick_cell_geometry(panel_w: u16, panel_h: u16) -> CellGeom {
    if panel_w >= 100 && panel_h >= 50 {
        CellGeom {
            cell_w: 12,
            cell_h: 6,
        }
    } else if panel_w >= 84 && panel_h >= 42 {
        CellGeom {
            cell_w: 10,
            cell_h: 5,
        }
    } else if panel_w >= 68 && panel_h >= 34 {
        CellGeom {
            cell_w: 8,
            cell_h: 4,
        }
    } else if panel_w >= 52 && panel_h >= 26 {
        CellGeom {
            cell_w: 6,
            cell_h: 3,
        }
    } else {
        CellGeom {
            cell_w: 4,
            cell_h: 2,
        }
    }
}

fn inner_of(panel: Rect) -> Rect {
    Rect {
        x: panel.x.saturating_add(1),
        y: panel.y.saturating_add(1),
        width: panel.width.saturating_sub(2),
        height: panel.height.saturating_sub(2),
    }
}

/// Compute board geometry from the board panel area (including its frame).
///
/// Reserves 2 columns on each side for rank gutters (`"8 "` / `" 8"`) outside
/// the board border rim, so the Kitty/HD image protocol never covers or
/// crowds out the rank labels.
pub fn geometry(panel: Rect, model: &Model) -> BoardGeometry {
    let inner = inner_of(panel);
    let geom = pick_cell_geometry(panel.width, panel.height);
    let board_w = BOARD_SIZE as u16 * geom.cell_w;
    let board_h = BOARD_SIZE as u16 * geom.cell_h;
    // Reserve 2 columns left + 2 columns right for rank gutters, plus 1 column
    // each for the board rim. Total extra = 6 columns.
    let extra = 6u16;
    let avail_w = inner.width.saturating_sub(extra);
    let board_w_fit = board_w.min(avail_w);
    let board_x = inner
        .left()
        .saturating_add(3)
        .saturating_add((avail_w.saturating_sub(board_w_fit)) / 2);
    let board_y = inner
        .top()
        .saturating_add(inner.height.saturating_sub(board_h + 2) / 2 + 1);
    BoardGeometry {
        board_x,
        board_y,
        board_w: board_w_fit,
        board_h,
        cell_w: geom.cell_w,
        cell_h: geom.cell_h,
        flipped: !model.board.orientation_white_bottom,
    }
}

/// Screen cell rect for a board square, used by mouse input.
pub fn square_rect(panel: Rect, model: &Model, sq: Square) -> Option<Rect> {
    let g = geometry(panel, model);
    if g.cell_w == 0 || g.cell_h == 0 {
        return None;
    }
    let display_file = sq.file();
    let display_rank = sq.rank();
    let file = if g.flipped {
        7 - display_file
    } else {
        display_file
    };
    let rank = if g.flipped {
        display_rank
    } else {
        7 - display_rank
    };
    Some(Rect {
        x: g.board_x + file as u16 * g.cell_w,
        y: g.board_y + rank as u16 * g.cell_h,
        width: g.cell_w,
        height: g.cell_h,
    })
}

/// Map a terminal cell to a board square, if it lands inside the board.
pub fn square_at(panel: Rect, model: &Model, col: u16, row: u16) -> Option<Square> {
    let g = geometry(panel, model);
    if g.cell_w == 0 || g.cell_h == 0 {
        return None;
    }
    if col < g.board_x
        || col >= g.board_x + g.board_w
        || row < g.board_y
        || row >= g.board_y + g.board_h
    {
        return None;
    }
    let file = (col - g.board_x) / g.cell_w;
    let rank = (row - g.board_y) / g.cell_h;
    if file >= 8 || rank >= 8 {
        return None;
    }
    let display_file = if g.flipped { 7 - file } else { file };
    let display_rank = if g.flipped { rank } else { 7 - rank };
    Some(Square((display_rank * 8 + display_file) as u8))
}

fn rgb(theme: &UiPalette, triple: (u8, u8, u8)) -> RtColor {
    theme.rgb(triple)
}

fn piece_at(model: &Model, square: Square) -> Option<Piece> {
    model.board.board().piece_at(square)
}

fn king_square(model: &Model) -> Option<Square> {
    use crate::chess::engine::Engine;
    let engine = Engine::from_fen_or_start(&model.board.fen);
    engine.king_square(model.board.side_to_move)
}

/// The board widget renders an 8×8 grid with pieces, coordinates, highlights.
pub struct BoardWidget;

impl BoardWidget {
    #[allow(deprecated)]
    pub fn render(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette) {
        let flipped = !model.board.orientation_white_bottom;
        let cursor = model.board.cursor_square;
        let selection = model.board.selected_square;
        let legal_targets = &model.board.legal_targets;
        let last_move_from = model.board.last_move_from;
        let last_move_to = model.board.last_move_to;
        let in_check = model.board.in_check && model.board.game_over.is_none();
        let palette = model.board.board_skin.palette();

        // Tactical X-Ray: per-square control tints and crimson corners on
        // undefended friendly pieces (Phase 3).
        let xray = model.board.show_xray && model.board.game_over.is_none();
        let engine = if xray {
            Some(Engine::from_fen_or_start(&model.board.fen))
        } else {
            None
        };
        let my_color = model.board.my_color.unwrap_or(Color::White);
        let opp_color = match my_color {
            Color::White => Color::Black,
            Color::Black => Color::White,
        };

        let piece_style = model.config.piece_style;
        let skin_name = model.board.board_skin.name();
        let game_over = model.board.game_over.is_some();

        // Outcome-aware board border accent (kept inside the sidebar so the
        // HD board stays unobstructed).
        let board_border_color = model.board.game_over.as_ref().and_then(|go| {
            let is_draw = go.reason.contains("stalemate")
                || go.reason.contains("threefold")
                || go.reason.contains("50-move")
                || go.reason.contains("insufficient")
                || go.reason.contains("draw");
            if is_draw {
                Some(RtColor::Rgb(0x38, 0xBD, 0xF8))
            } else if go.reason.contains("checkmate") {
                let white_won = go.result == "white_win" || go.reason.contains("White wins");
                let my_color = model.board.my_color.unwrap_or(Color::White);
                let winner = if white_won {
                    Color::White
                } else {
                    Color::Black
                };
                let is_bot = model.board.opponent_is_bot || model.board.opponent_name == "Easy";
                if !is_bot {
                    // Pass & Play: gold
                    Some(RtColor::Rgb(0xF5, 0x9E, 0x0B))
                } else if winner == my_color {
                    // Victory: emerald
                    Some(RtColor::Rgb(0x22, 0xC5, 0x5E))
                } else {
                    // Defeat: muted crimson
                    Some(RtColor::Rgb(0x7F, 0x1D, 0x1D))
                }
            } else {
                None
            }
        });

        // On Game Over the mated side is the side to move; resolve its king
        // once so we can tint the mated king square crimson. (Pure: the
        // engine is stateless and cheap to construct per frame.)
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

        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(board_border_color.map_or_else(
                || theme.style(Role::Border),
                |c| theme.style(Role::Border).fg(c),
            ))
            .title(
                Title::from(" termchess ")
                    .position(Position::Top)
                    .alignment(Alignment::Left),
            )
            .title(
                Title::from(format!(" {piece_style} · {skin_name} "))
                    .position(Position::Top)
                    .alignment(Alignment::Right),
            )
            .title_style(theme.style(Role::Accent).add_modifier(Modifier::BOLD));
        let inner = block.inner(area);
        block.render(area, buf);

        let g = geometry(area, model);

        // Tournament board rim: a crisp 1-cell thin rounded frame hugging the
        // outside of the 8×8 grid (between the squares and the coordinates).
        let rim_color = match model.board.board_skin {
            crate::ui::theme::BoardSkin::WalnutWood => RtColor::Rgb(0x5C, 0x40, 0x24),
            _ => RtColor::Rgb(0x2D, 0x35, 0x45),
        };
        let rim_style = theme.style(Role::Border).fg(rim_color);
        let rim_x = g.board_x.saturating_sub(1);
        let rim_y = g.board_y.saturating_sub(1);
        let rim_w = g.board_w.saturating_add(2);
        let rim_h = g.board_h.saturating_add(2);
        if rim_x < area.right() && rim_y < area.bottom() {
            for (x, y, ch) in [
                (rim_x, rim_y, "╭"),
                (rim_x.saturating_add(rim_w.saturating_sub(1)), rim_y, "╮"),
                (rim_x, rim_y.saturating_add(rim_h.saturating_sub(1)), "╰"),
                (
                    rim_x.saturating_add(rim_w.saturating_sub(1)),
                    rim_y.saturating_add(rim_h.saturating_sub(1)),
                    "╯",
                ),
            ] {
                if x < area.right() && y < area.bottom() {
                    if let Some(cell) = buf.cell_mut(ratatui::layout::Position::from((x, y))) {
                        cell.set_symbol(ch);
                        cell.set_style(rim_style);
                    }
                }
            }
            for x in (rim_x.saturating_add(1))..(rim_x.saturating_add(rim_w).saturating_sub(1)) {
                for y in [rim_y, rim_y.saturating_add(rim_h.saturating_sub(1))] {
                    if x < area.right() && y < area.bottom() {
                        if let Some(cell) = buf.cell_mut(ratatui::layout::Position::from((x, y))) {
                            cell.set_symbol("─");
                            cell.set_style(rim_style);
                        }
                    }
                }
            }
            for y in (rim_y.saturating_add(1))..(rim_y.saturating_add(rim_h).saturating_sub(1)) {
                for x in [rim_x, rim_x.saturating_add(rim_w.saturating_sub(1))] {
                    if x < area.right() && y < area.bottom() {
                        if let Some(cell) = buf.cell_mut(ratatui::layout::Position::from((x, y))) {
                            cell.set_symbol("│");
                            cell.set_style(rim_style);
                        }
                    }
                }
            }
        }

        // Top file coordinates (one row above the board rim).
        for file in 0..8u8 {
            let display_file = if flipped { 7 - file } else { file };
            let ch = (b'a' + display_file) as char;
            let cx = g.board_x + file as u16 * g.cell_w + g.cell_w / 2;
            let y = g.board_y.saturating_sub(2);
            if y >= inner.top() && cx < inner.right() {
                Paragraph::new(Line::from(Span::styled(
                    ch.to_string(),
                    theme.style(Role::Muted),
                )))
                .render(
                    Rect {
                        x: cx,
                        y,
                        width: 1,
                        height: 1,
                    },
                    buf,
                );
            }
        }

        for rank in 0..8u8 {
            let display_rank = if flipped { rank } else { 7 - rank };
            let rank_label = (b'1' + display_rank) as char;
            let left_y = g.board_y + rank as u16 * g.cell_h + g.cell_h / 2;

            if g.board_x >= inner.left().saturating_add(3) {
                Paragraph::new(Line::from(Span::styled(
                    format!("{rank_label} "),
                    theme.style(Role::Muted),
                )))
                .render(
                    Rect {
                        x: g.board_x.saturating_sub(3),
                        y: left_y,
                        width: 2,
                        height: 1,
                    },
                    buf,
                );
            }

            let right_x = g.board_x + g.board_w + 1;
            if right_x.saturating_add(2) <= inner.right() {
                Paragraph::new(Line::from(Span::styled(
                    format!(" {rank_label}"),
                    theme.style(Role::Muted),
                )))
                .render(
                    Rect {
                        x: right_x,
                        y: left_y,
                        width: 2,
                        height: 1,
                    },
                    buf,
                );
            }

            let interior = Rect {
                x: g.board_x,
                y: g.board_y,
                width: g.board_w,
                height: g.board_h,
            };

            // Half-block base layer: board is always visible even when HD
            // graphics protocol is unavailable.
            for file in 0..8u8 {
                let display_file = if flipped { 7 - file } else { file };
                let square = Square(display_rank * 8 + display_file);
                let x = g.board_x + file as u16 * g.cell_w;
                let y = g.board_y + rank as u16 * g.cell_h;

                let is_light = (display_rank + display_file) % 2 == 0;
                let base = if is_light {
                    palette.light
                } else {
                    palette.dark
                };
                let mut bg = rgb(theme, base);

                if last_move_from == Some(square) || last_move_to == Some(square) {
                    let lm = if is_light {
                        palette.last_move_light
                    } else {
                        palette.last_move_dark
                    };
                    bg = rgb(theme, lm);
                }
                if in_check && king_square(model) == Some(square) {
                    bg = rgb(theme, palette.check);
                }
                if selection == Some(square) {
                    bg = rgb(theme, palette.selected);
                }
                // Game over: hide the bright yellow cursor square entirely so
                // it never sits arbitrarily on a non-mating square.
                if !game_over && cursor == square {
                    bg = rgb(theme, palette.cursor);
                }
                // On checkmate, tint the mated King's square dark crimson so
                // the checkmate pattern reads at a glance.
                if mated_king == Some(square) {
                    bg = rgb(theme, (0x99, 0x1B, 0x1B));
                }

                // X-Ray: cool cyan/emerald tint when you control more; warm
                // crimson tint when opponent controls more.
                if let Some(eng) = &engine {
                    let my = eng.control_count(square, my_color);
                    let opp = eng.control_count(square, opp_color);
                    match my.cmp(&opp) {
                        std::cmp::Ordering::Greater => {
                            // Cool emerald/cyan: +14 G/B lift.
                            bg = xray_tint_bg(bg, 0, 14, 14);
                        }
                        std::cmp::Ordering::Less => {
                            // Warm crimson: +18 R lift.
                            bg = xray_tint_bg(bg, 18, 0, 0);
                        }
                        std::cmp::Ordering::Equal => {}
                    }
                }

                let bg_style = theme.style(Role::Bg).bg(bg);
                for dy in 0..g.cell_h {
                    Line::from(Span::styled(" ".repeat(g.cell_w as usize), bg_style)).render(
                        Rect {
                            x,
                            y: y + dy,
                            width: g.cell_w,
                            height: 1,
                        },
                        buf,
                    );
                }

                if let Some(piece) = piece_at(model, square) {
                    let cell_rect = Rect {
                        x,
                        y,
                        width: g.cell_w,
                        height: g.cell_h,
                    };
                    match piece_style {
                        PieceStyle::Pixel => {
                            render_piece_to_square(buf, cell_rect, &piece, bg, theme);
                        }
                        PieceStyle::Unicode | PieceStyle::Ascii => {
                            render_fallback_glyph(buf, cell_rect, &piece, bg, piece_style);
                        }
                        PieceStyle::Hd => {
                            render_piece_to_square(buf, cell_rect, &piece, bg, theme);
                        }
                    }
                }

                if legal_targets.contains(&square) {
                    let has_piece = piece_at(model, square).is_some();
                    if has_piece {
                        let color = rgb(theme, palette.legal_capture);
                        let style = theme.style(Role::Fg).fg(color).bg(bg);
                        let y = y + g.cell_h / 2;
                        if let Some(cell) = buf.cell_mut(ratatui::layout::Position::from((x, y))) {
                            cell.set_symbol("[");
                            cell.set_style(style);
                        }
                        let rx = x + g.cell_w.saturating_sub(1);
                        if let Some(cell) = buf.cell_mut(ratatui::layout::Position::from((rx, y))) {
                            cell.set_symbol("]");
                            cell.set_style(style);
                        }
                    } else {
                        let color = rgb(theme, palette.legal_empty);
                        let dot = "●";
                        let dx = x + g.cell_w / 2;
                        let dy = y + g.cell_h / 2;
                        Paragraph::new(Span::styled(dot, theme.style(Role::Fg).fg(color).bg(bg)))
                            .render(
                                Rect {
                                    x: dx,
                                    y: dy,
                                    width: 1,
                                    height: 1,
                                },
                                buf,
                            );
                    }
                }

                // Premove highlight: crisp cyan frame around queued from/to.
                if let Some(premove) = &model.board.queued_premove {
                    if premove.from == square || premove.to == square {
                        let last = g.cell_h.saturating_sub(1);
                        let frame_style =
                            theme.style(Role::Accent).fg(RtColor::Rgb(0x06, 0xB6, 0xD4));
                        // Top/bottom edges.
                        for dx in 0..g.cell_w {
                            if let Some(cell) =
                                buf.cell_mut(ratatui::layout::Position::from((x + dx, y)))
                            {
                                cell.set_symbol("─");
                                cell.set_style(frame_style);
                            }
                            if let Some(cell) =
                                buf.cell_mut(ratatui::layout::Position::from((x + dx, y + last)))
                            {
                                cell.set_symbol("─");
                                cell.set_style(frame_style);
                            }
                        }
                        // Left/right edges.
                        for dy in 1..last {
                            if let Some(cell) =
                                buf.cell_mut(ratatui::layout::Position::from((x, y + dy)))
                            {
                                cell.set_symbol("│");
                                cell.set_style(frame_style);
                            }
                            if let Some(cell) = buf.cell_mut(ratatui::layout::Position::from((
                                x + g.cell_w.saturating_sub(1),
                                y + dy,
                            ))) {
                                cell.set_symbol("│");
                                cell.set_style(frame_style);
                            }
                        }
                    }
                }

                // Jump labels: draw a `[f]` pill centered on labeled tiles
                // (pure-text mode; HD mode draws a keycap badge in hd_board).
                if model.config.piece_style != PieceStyle::Hd && model.board.jump_mode {
                    if let Some(key) = jump_label_for(model, square) {
                        draw_jump_pill(buf, x, y, g.cell_w, g.cell_h, key, theme);
                    }
                }

                // Ghost preview: sky-cyan tint on SAN-candidate squares.
                if model.board.san_input.is_empty() {
                } else {
                    let ghosts = ghost_squares(model);
                    if ghosts.contains(&square) {
                        let ghost_style = theme.style(Role::Bg).bg(RtColor::Rgb(0x38, 0xBD, 0xF8));
                        for dy in 0..g.cell_h {
                            Line::from(Span::styled(" ".repeat(g.cell_w as usize), ghost_style))
                                .render(
                                    Rect {
                                        x,
                                        y: y + dy,
                                        width: g.cell_w,
                                        height: 1,
                                    },
                                    buf,
                                );
                        }
                    }
                }
            }

            // HD terminal-graphics overlay (enhancement only).
            if model.config.piece_style == PieceStyle::Hd {
                let _drew_hd = HD_BOARD.with(|cell| {
                    cell.borrow_mut()
                        .render(buf, interior, model, theme, &palette)
                });
            }
        }

        // Bottom file coordinates (one row below the board rim).
        for file in 0..8u8 {
            let display_file = if flipped { 7 - file } else { file };
            let ch = (b'a' + display_file) as char;
            let cx = g.board_x + file as u16 * g.cell_w + g.cell_w / 2;
            let y = g.board_y + g.board_h + 1;
            if y < inner.bottom() && cx < inner.right() {
                Paragraph::new(Line::from(Span::styled(
                    ch.to_string(),
                    theme.style(Role::Muted),
                )))
                .render(
                    Rect {
                        x: cx,
                        y,
                        width: 1,
                        height: 1,
                    },
                    buf,
                );
            }
        }

        // Subtle one-line status below the board: square typing or check.
        render_status_line(buf, inner, g, model, theme);
    }
}

/// Subtle one-line status directly below the bottom `a–h` coordinates: the
/// SAN ghost preview, coach whisper after undo, premove indicator, square
/// typing, or check. Hidden immediately on Game Over.
fn render_status_line(
    buf: &mut Buffer,
    inner: Rect,
    g: BoardGeometry,
    model: &Model,
    theme: &UiPalette,
) {
    use ratatui::style::Modifier;
    use ratatui::text::Span;

    let in_check = model.board.in_check && model.board.game_over.is_none();
    let my_color = model.board.my_color.unwrap_or(Color::White);
    let is_turn = model.board.side_to_move == my_color && model.board.game_over.is_none();

    // Priority: coach whisper > premove > SAN ghost > square typing > check.
    let (text, style) = if let Some(whisper) = &model.board.coach_whisper {
        let base = theme.style(Role::Muted);
        (format!(" {whisper}"), base)
    } else if let Some(premove) = &model.board.queued_premove {
        let label = format!("Premove: {}  [Esc] cancel", premove.san);
        (
            format!(" {label}"),
            theme.style(Role::Accent).fg(RtColor::Rgb(0x06, 0xB6, 0xD4)),
        )
    } else if !model.board.san_input.is_empty() {
        let matches = san_prefix_matches(&model.board.fen, &model.board.san_input);
        let text = if matches.len() == 1 {
            format!("Move: {}", matches[0].san)
        } else {
            let last = model.board.san_input.chars().last().unwrap_or('_');
            format!("Move: {last}_ ({} matches)", matches.len())
        };
        (format!(" {text}"), theme.style(Role::Highlight))
    } else if let Some(file) = model.board.square_typing_file {
        (format!(" Move: {file} → _"), theme.style(Role::Highlight))
    } else if in_check && is_turn {
        (
            " Check ".to_string(),
            theme
                .style(Role::Error)
                .fg(RtColor::Rgb(0xEF, 0x44, 0x44))
                .add_modifier(Modifier::BOLD),
        )
    } else {
        return;
    };

    let width = text.chars().count() as u16;
    let x = g.board_x + g.board_w.saturating_sub(width) / 2;
    let y = g.board_y.saturating_add(g.board_h).saturating_add(2);
    if y >= inner.top() && y < inner.bottom() && x < inner.right() {
        let rect = Rect {
            x: x.max(inner.left()),
            y,
            width: width.min(inner.width),
            height: 1,
        };
        Paragraph::new(Line::from(Span::styled(text, style))).render(rect, buf);
    }
}

/// Expose the skin palette for the sidebar/widgets.
pub fn active_palette(model: &Model) -> BoardPalette {
    model.board.board_skin.palette()
}

/// Lift RGB channels of a ratatui RGB color by `amt` (clamped at 255).
fn xray_tint_bg(bg: RtColor, r: u8, g: u8, b: u8) -> RtColor {
    let lift = |c: u8, a: u8| (c as u16 + a as u16).min(255) as u8;
    match bg {
        RtColor::Rgb(r0, g0, b0) => RtColor::Rgb(lift(r0, r), lift(g0, g), lift(b0, b)),
        _ => bg,
    }
}

/// Return the jump-label home-row key for `square`, if any (stage 0 = pieces,
/// stage 1 = targets).
fn jump_label_for(model: &Model, square: Square) -> Option<char> {
    let b = &model.board;
    if !b.jump_mode {
        return None;
    }
    match b.jump_stage {
        0 => b
            .jump_piece_map
            .iter()
            .find(|(_, s)| *s == square)
            .map(|(k, _)| *k),
        1 => b
            .jump_target_map
            .iter()
            .find(|(_, s)| *s == square)
            .map(|(k, _)| *k),
        _ => None,
    }
}

/// Draw a `[f]` pill centered on a tile (pure-text jump labels).
fn draw_jump_pill(buf: &mut Buffer, x: u16, y: u16, w: u16, h: u16, key: char, theme: &UiPalette) {
    use ratatui::style::Modifier;
    use ratatui::text::Span;

    let pill = format!("[{key}]");
    let pill_w = pill.chars().count() as u16;
    if w < pill_w || h == 0 {
        return;
    }
    let dx = x + (w.saturating_sub(pill_w)) / 2;
    let dy = y + h / 2;
    let style = theme
        .style(Role::Accent)
        .fg(RtColor::Rgb(0x0B, 0x0C, 0x11))
        .bg(RtColor::Rgb(0xF5, 0x9E, 0x0B))
        .add_modifier(Modifier::BOLD);
    Paragraph::new(Line::from(Span::styled(pill, style))).render(
        Rect {
            x: dx.max(x),
            y: dy.min(y + h.saturating_sub(1)),
            width: pill_w.min(w),
            height: 1,
        },
        buf,
    );
}
