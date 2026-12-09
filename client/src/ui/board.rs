//! Board widget: high-contrast chessboard with coordinates, legal-move dots,
//! capture brackets, check highlight, last-move tint, and Braille/Unicode/
//! half-block piece rendering. Board colours come from the active skin.
//!
//! Render-only: never mutates `Model`.

use crate::chess::board::{Color, Piece, Square};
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
/// Thresholds are measured against the board panel area (including its
/// frame), so an 8×4 tile needs a ~68×34 panel, a 10×5 tile ~84×42, and a
/// 12×6 tile ~100×50.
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
pub fn geometry(panel: Rect, model: &Model) -> BoardGeometry {
    let inner = inner_of(panel);
    let geom = pick_cell_geometry(panel.width, panel.height);
    let board_w = BOARD_SIZE as u16 * geom.cell_w;
    let board_h = BOARD_SIZE as u16 * geom.cell_h;
    let board_x = inner
        .left()
        .saturating_add(inner.width.saturating_sub(board_w) / 2);
    let board_y = inner
        .top()
        .saturating_add(inner.height.saturating_sub(board_h + 2) / 2 + 1);
    BoardGeometry {
        board_x,
        board_y,
        board_w,
        board_h,
        cell_w: geom.cell_w,
        cell_h: geom.cell_h,
        flipped: !model.board.orientation_white_bottom,
    }
}

/// Screen cell rect for a board square, used by animations and mouse input.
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
        let in_check = model.board.in_check;
        let flash_active = model
            .board
            .move_flash_at
            .map(|t| t.elapsed().as_millis() < 180)
            .unwrap_or(false);
        let flash_from = model.board.move_flash_from;
        let flash_to = model.board.move_flash_to;
        let palette = model.board.board_skin.palette();

        let skin_name = model.board.board_skin.name();
        let title = format!(" board · {} · {} ", model.config.piece_style, skin_name);
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(theme.style(Role::Border))
            .title(
                Title::from(title)
                    .position(Position::Top)
                    .alignment(Alignment::Left),
            );
        let block = block.title_style(theme.style(Role::Accent).add_modifier(Modifier::BOLD));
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
            // Corners.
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
            // Top and bottom sides.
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
            // Left and right sides.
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

        // Top file coordinates (one row above the board rim so the panel's
        // top border is never overwritten).
        for file in 0..8u8 {
            let display_file = if flipped { 7 - file } else { file };
            let ch = (b'a' + display_file) as char;
            let cx = g.board_x + file as u16 * g.cell_w + g.cell_w / 2;
            let y = g.board_y.saturating_sub(2);
            if y > area.top() && cx < inner.right() {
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

            // Left rank gutter — two cols clear of the board rim.
            if g.board_x >= 3 {
                Paragraph::new(Line::from(Span::styled(
                    format!("{rank_label} "),
                    theme.style(Role::Muted),
                )))
                .render(
                    Rect {
                        x: g.board_x - 3,
                        y: left_y,
                        width: 2,
                        height: 1,
                    },
                    buf,
                );
            }

            // Right rank gutter — mirrors the left gutter so both edges print
            // 8..1 (or 1..8 when flipped), never repeated `8`s.
            let right_x = g.board_x + g.board_w + 1;
            if right_x + 2 <= area.right() {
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

            // HD pixel-art layer: composite squares, pieces, highlights and
            // legal markers into a single nearest-neighbour-scaled image.
            // Skips the half-block grid below; falls back to half-blocks when
            // no graphics protocol is detected.
            let drew_hd = if model.config.piece_style == PieceStyle::Hd {
                let interior = Rect {
                    x: g.board_x,
                    y: g.board_y,
                    width: g.board_w,
                    height: g.board_h,
                };
                HD_BOARD.with(|cell| {
                    cell.borrow_mut()
                        .render(buf, interior, model, theme, &palette)
                })
            } else {
                false
            };
            if drew_hd {
                // drawn via the HD pixel-art renderer
            } else {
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

                    if flash_active && (flash_from == Some(square) || flash_to == Some(square)) {
                        bg = rgb(theme, palette.flash);
                    }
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
                    if cursor == square {
                        bg = rgb(theme, palette.cursor);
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
                        match model.config.piece_style {
                            PieceStyle::Pixel => {
                                render_piece_to_square(buf, cell_rect, &piece, bg, theme);
                            }
                            PieceStyle::Unicode | PieceStyle::Ascii => {
                                render_fallback_glyph(
                                    buf,
                                    cell_rect,
                                    &piece,
                                    bg,
                                    model.config.piece_style,
                                );
                            }
                            PieceStyle::Hd => {
                                // HD protocol unavailable: fall back to
                                // half-block pixel art so pieces still show.
                                render_piece_to_square(buf, cell_rect, &piece, bg, theme);
                            }
                        }
                    }

                    if legal_targets.contains(&square) {
                        let has_piece = piece_at(model, square).is_some();
                        if has_piece {
                            // Capture brackets in red.
                            let color = rgb(theme, palette.legal_capture);
                            let style = theme.style(Role::Fg).fg(color).bg(bg);
                            let y = y + g.cell_h / 2;
                            if let Some(cell) =
                                buf.cell_mut(ratatui::layout::Position::from((x, y)))
                            {
                                cell.set_symbol("[");
                                cell.set_style(style);
                            }
                            let rx = x + g.cell_w.saturating_sub(1);
                            if let Some(cell) =
                                buf.cell_mut(ratatui::layout::Position::from((rx, y)))
                            {
                                cell.set_symbol("]");
                                cell.set_style(style);
                            }
                        } else {
                            let color = rgb(theme, palette.legal_empty);
                            let dot = "●";
                            let dx = x + g.cell_w / 2;
                            let dy = y + g.cell_h / 2;
                            Paragraph::new(Span::styled("", theme.style(Role::Fg))).render(
                                Rect {
                                    x: dx,
                                    y: dy,
                                    width: 1,
                                    height: 1,
                                },
                                buf,
                            );
                            Paragraph::new(Span::styled(
                                dot,
                                theme.style(Role::Fg).fg(color).bg(bg),
                            ))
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
                }
            }
        }

        // Bottom file coordinates (one row below the board rim).
        for file in 0..8u8 {
            let display_file = if flipped { 7 - file } else { file };
            let ch = (b'a' + display_file) as char;
            let cx = g.board_x + file as u16 * g.cell_w + g.cell_w / 2;
            let y = g.board_y + g.board_h + 1;
            if y < area.bottom() && cx < inner.right() {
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

        // Live status strip directly below the board: active turn / check /
        // partial coordinate buffer.
        render_status_strip(buf, inner, g, model, theme);

        // Promotion picker hint.
        if model.board.promotion_overlay {
            let hint = " [Q] Queen  [R] Rook  [B] Bishop  [N] Knight ";
            let rect = Rect {
                x: g.board_x,
                y: g.board_y + g.board_h + 1,
                width: inner.width.min(g.board_w + 4),
                height: 1,
            };
            Paragraph::new(Line::from(Span::styled(hint, theme.style(Role::Accent))))
                .render(rect, buf);
        }

        // Pending square-typing file, e.g. `e_`.
        if let Some(file) = model.board.square_typing_file {
            let hint = format!(" {file}_ ");
            let rect = Rect {
                x: inner.left(),
                y: inner.bottom().saturating_sub(1),
                width: hint.len() as u16,
                height: 1,
            };
            Paragraph::new(Line::from(Span::styled(hint, theme.style(Role::Highlight))))
                .render(rect, buf);
        }

        // 1-column material advantage bar, toggled with `E`.
        if model.board.show_material {
            render_material_bar(buf, inner, g, model, theme, &palette);
        }

        // Check banner.
        if in_check {
            let banner = " CHECK! ";
            let w = banner.chars().count() as u16;
            let x = g.board_x + g.board_w.saturating_sub(w) / 2;
            let y = if g.board_y > inner.top() {
                g.board_y - 1
            } else {
                g.board_y
            };
            Paragraph::new(Line::from(Span::styled(
                banner,
                theme
                    .style(Role::Error)
                    .fg(RtColor::Rgb(0xFF, 0xFF, 0xFF))
                    .bg(rgb(theme, palette.check))
                    .add_modifier(Modifier::BOLD),
            )))
            .render(
                Rect {
                    x,
                    y,
                    width: w,
                    height: 1,
                },
                buf,
            );
        }
    }
}

/// Draw the 1-column vertical material advantage bar, 2 cols to the left of
/// the left rank gutter (same height as the 8×8 board). Bottom fill in warm
/// ivory for White's share, top fill in slate for Black's share, using `█` /
/// `▀` half-steps so material swings animate smoothly on captures. Shows the
/// compact net advantage (`+3`) at the top when non-zero. Toggled with `e`.
fn render_material_bar(
    buf: &mut Buffer,
    inner: Rect,
    g: BoardGeometry,
    model: &Model,
    theme: &UiPalette,
    _palette: &BoardPalette,
) {
    use crate::chess::engine::Engine;
    let engine = Engine::from_fen_or_start(&model.board.fen);
    let balance = engine.material_balance();
    if balance == 0 {
        return;
    }
    // 2 cols to the left of the left rank gutter (gutter starts at board_x-3).
    let x = g.board_x.saturating_sub(5);
    if x >= inner.left() && x < inner.right() {
        let units = (balance.abs() / 100).min(g.board_h as i32) as u16;
        let (start_y, fill_symbol, fill_style) = if balance > 0 {
            // White ahead: fill from the bottom up in warm ivory.
            (
                g.board_y.saturating_add(g.board_h.saturating_sub(units)),
                "█",
                theme.style(Role::Fg).fg(RtColor::Rgb(0xE8, 0xDE, 0xC8)),
            )
        } else {
            // Black ahead: fill from the top down in slate.
            (
                g.board_y,
                "▀",
                theme.style(Role::Fg).fg(RtColor::Rgb(0x3D, 0x42, 0x5A)),
            )
        };
        for i in 0..units {
            let y = start_y.saturating_add(i);
            if y >= g.board_y.saturating_add(g.board_h) {
                break;
            }
            if let Some(cell) = buf.cell_mut(ratatui::layout::Position::from((x, y))) {
                cell.set_symbol(fill_symbol);
                cell.set_style(fill_style);
            }
        }
        // Compact net advantage at the top of the bar.
        let advantage = if balance > 0 {
            format!("+{}", balance / 100)
        } else {
            format!("{}", balance / 100)
        };
        let top_y = g.board_y.saturating_sub(1);
        if top_y >= inner.top() && top_y < inner.bottom() {
            let rect = Rect {
                x: x.saturating_sub(2),
                y: top_y,
                width: advantage.len().saturating_add(3) as u16,
                height: 1,
            };
            if rect.right() <= inner.right() {
                Paragraph::new(Line::from(Span::styled(
                    format!(" {advantage} "),
                    theme
                        .style(Role::Accent)
                        .add_modifier(ratatui::style::Modifier::BOLD),
                )))
                .render(rect, buf);
            }
        }
    }
}

/// Live status strip directly below the board: active turn / check /
/// partial coordinate buffer. Centered one line under the bottom `a–h`
/// coordinates.
fn render_status_strip(
    buf: &mut Buffer,
    inner: Rect,
    g: BoardGeometry,
    model: &Model,
    theme: &UiPalette,
) {
    use ratatui::style::Modifier;
    let in_check = model.board.in_check;
    let game_over = model.board.game_over.shown;
    let my_color = model.board.my_color.unwrap_or(Color::White);
    let is_turn = model.board.side_to_move == my_color && !game_over;

    let mut parts: Vec<ratatui::text::Span> = Vec::new();
    if in_check {
        parts.push(Span::styled(
            " >> CHECK! << ",
            theme
                .style(Role::Error)
                .fg(RtColor::Rgb(0xEF, 0x44, 0x44))
                .add_modifier(Modifier::BOLD),
        ));
    } else if is_turn {
        parts.push(Span::styled(
            " ● Your turn ",
            theme.style(Role::Success).add_modifier(Modifier::BOLD),
        ));
    } else if model.board.local_bot_active || model.board.opponent_is_bot {
        parts.push(Span::styled(
            format!(" ◌ {} thinking... ", model.board.opponent_name),
            theme.style(Role::Warn),
        ));
    }
    if let Some(file) = model.board.square_typing_file {
        parts.push(Span::styled(
            format!(" Square: {file}_ "),
            theme.style(Role::Highlight),
        ));
    } else if let Some(sel) = model.board.selected_square {
        parts.push(Span::styled(
            format!(" Selected: {} ", sel.to_alg()),
            theme.style(Role::Highlight),
        ));
    }
    if parts.is_empty() {
        return;
    }
    let text: String = parts.iter().map(|p| p.content.as_ref()).collect();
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
        Paragraph::new(Line::from(Span::styled(text, theme.style(Role::Fg)))).render(rect, buf);
    }
}

/// Expose the skin palette for the sidebar/status widgets.
pub fn active_palette(model: &Model) -> BoardPalette {
    model.board.board_skin.palette()
}
