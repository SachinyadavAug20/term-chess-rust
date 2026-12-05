//! Board widget: high-contrast chessboard with coordinates, legal-move dots,
//! check highlight, move flash, and clean centered Unicode piece glyphs.
//! Render-only: never mutates `Model`.

use crate::chess::board::{Color as ChessColor, Piece, PieceKind, Square};
use crate::model::Model;
use crate::ui::theme::{
    Role, Theme, BOARD_CHECK, BOARD_CURSOR, BOARD_DARK, BOARD_FLASH, BOARD_LAST_MOVE_DARK,
    BOARD_LAST_MOVE_LIGHT, BOARD_LEGAL_CAPTURE, BOARD_LEGAL_EMPTY, BOARD_LIGHT, BOARD_SELECTED,
    PIECE_BLACK_RIM, PIECE_WHITE_SHADOW,
};
use crate::ui::widgets::GlyphSet;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color as RtColor, Modifier};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Widget};

// Terminal character cells are ~2x taller than wide, so a 6x3 cell ratio
// yields a visually square tile.
const BOARD_SIZE: u8 = 8;
const CELL_W: u16 = 6;
const CELL_H: u16 = 3;

/// Unicode chess piece glyphs (filled, bold for instant recognition).
fn piece_glyph(piece: &Piece) -> &'static str {
    match (piece.kind, piece.color) {
        (PieceKind::King, ChessColor::White) => "♔",
        (PieceKind::Queen, ChessColor::White) => "♕",
        (PieceKind::Rook, ChessColor::White) => "♖",
        (PieceKind::Bishop, ChessColor::White) => "♗",
        (PieceKind::Knight, ChessColor::White) => "♘",
        (PieceKind::Pawn, ChessColor::White) => "♙",
        (PieceKind::King, ChessColor::Black) => "♚",
        (PieceKind::Queen, ChessColor::Black) => "♛",
        (PieceKind::Rook, ChessColor::Black) => "♜",
        (PieceKind::Bishop, ChessColor::Black) => "♝",
        (PieceKind::Knight, ChessColor::Black) => "♞",
        (PieceKind::Pawn, ChessColor::Black) => "♟",
    }
}

/// Render a piece glyph centered in a 6x3 tile with 1-char margins on sides.
fn render_piece(buf: &mut Buffer, x: u16, y: u16, piece: &Piece, bg: RtColor) {
    let glyph = piece_glyph(piece);
    let body_color = if piece.color == ChessColor::White {
        RtColor::Rgb(0xFF, 0xFF, 0xFF)
    } else {
        RtColor::Rgb(0x11, 0x11, 0x11)
    };
    let rim_color = if piece.color == ChessColor::White {
        RtColor::Rgb(
            PIECE_WHITE_SHADOW.0,
            PIECE_WHITE_SHADOW.1,
            PIECE_WHITE_SHADOW.2,
        )
    } else {
        RtColor::Rgb(PIECE_BLACK_RIM.0, PIECE_BLACK_RIM.1, PIECE_BLACK_RIM.2)
    };

    // Middle row: glyph at offset 2-3
    for (dx, ch) in glyph.chars().enumerate() {
        let rect = Rect {
            x: x + 2 + dx as u16,
            y: y + 1,
            width: 1,
            height: 1,
        };
        let style = ratatui::style::Style::new()
            .fg(body_color)
            .bg(bg)
            .add_modifier(Modifier::BOLD);
        Line::from(Span::styled(ch.to_string(), style)).render(rect, buf);
    }

    // Bottom row: pedestal at offset 2-3
    for dx in 2..4 {
        let rect = Rect {
            x: x + dx as u16,
            y: y + 2,
            width: 1,
            height: 1,
        };
        let style = ratatui::style::Style::new().fg(rim_color).bg(bg);
        Line::from(Span::styled("▀".to_string(), style)).render(rect, buf);
    }
}

/// The board widget renders an 8x8 grid with pieces, coordinates, and highlights.
pub struct BoardWidget;

impl BoardWidget {
    /// Render the board into the given area.
    pub fn render(buf: &mut Buffer, area: Rect, model: &Model, theme: &Theme) {
        let glyphs = GlyphSet::from_config(model.config.ascii);
        let _ = glyphs;
        let flipped = !model.board.orientation_white_bottom;
        let cursor = model.board.cursor_square;
        let selection = model.board.selected_square;
        let legal_targets = &model.board.legal_targets;
        let last_move_from = model.board.last_move_from;
        let last_move_to = model.board.last_move_to;
        let in_check = model.board.in_check;
        let flash_from = model.board.move_flash_from;
        let flash_to = model.board.move_flash_to;

        let title = if model.board.opponent_is_bot {
            if model.config.offline {
                format!(" [OFFLINE BOT · {}]", model.board.opponent_name)
            } else {
                format!(" [BOT · {}]", model.board.opponent_name)
            }
        } else {
            " board ".to_string()
        };
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(theme.style(Role::Border))
            .title(Span::styled(title, theme.style(Role::Accent)))
            .title_style(theme.style(Role::Accent));
        let inner_area = block.inner(area);
        block.render(area, buf);

        let board_w = BOARD_SIZE as u16 * CELL_W;
        let board_h = BOARD_SIZE as u16 * CELL_H;
        let board_x = inner_area.left() + (inner_area.width.saturating_sub(board_w + 4)) / 2;
        let board_y = inner_area.top() + (inner_area.height.saturating_sub(board_h + 2)) / 2;

        // Top file coordinates — centered exactly over each column.
        for file in 0..8u8 {
            let display_file = if flipped { 7 - file } else { file };
            let ch = (b'a' + display_file) as char;
            let cx = board_x + (file as u16) * CELL_W + CELL_W / 2;
            let rect = Rect {
                x: cx,
                y: board_y.saturating_sub(1),
                width: 1,
                height: 1,
            };
            Paragraph::new(Line::from(Span::styled(
                ch.to_string(),
                theme.style(Role::Muted),
            )))
            .render(rect, buf);
        }

        // Render each rank.
        for rank in 0..8u8 {
            let display_rank = if flipped { rank } else { 7 - rank };
            let rank_label = (b'1' + display_rank) as char;

            // Left rank coordinate — centered vertically on middle row of cell.
            let left_rect = Rect {
                x: board_x.saturating_sub(2),
                y: board_y + (rank as u16) * CELL_H + 1,
                width: 2,
                height: 1,
            };
            Paragraph::new(Line::from(Span::styled(
                format!("{rank_label}"),
                theme.style(Role::Muted),
            )))
            .render(left_rect, buf);

            for file in 0..8u8 {
                let display_file = if flipped { 7 - file } else { file };
                let sq_idx = (display_rank * 8 + display_file) as usize;
                let square = Square(sq_idx as u8);

                let x = board_x + (file as u16) * CELL_W;
                let y = board_y + (rank as u16) * CELL_H;

                let is_light = (display_rank + display_file) % 2 == 0;
                let base_color = if is_light { BOARD_LIGHT } else { BOARD_DARK };
                let mut bg = RtColor::Rgb(base_color.0, base_color.1, base_color.2);

                // Move flash (amber tint).
                if let Some(f) = flash_from {
                    if f == square {
                        bg = RtColor::Rgb(BOARD_FLASH.0, BOARD_FLASH.1, BOARD_FLASH.2);
                    }
                }
                if let Some(t) = flash_to {
                    if t == square {
                        bg = RtColor::Rgb(BOARD_FLASH.0, BOARD_FLASH.1, BOARD_FLASH.2);
                    }
                }

                // Last move tint (olive/ochre).
                if let Some(from) = last_move_from {
                    if from == square {
                        let lm_color = if is_light {
                            BOARD_LAST_MOVE_LIGHT
                        } else {
                            BOARD_LAST_MOVE_DARK
                        };
                        bg = RtColor::Rgb(lm_color.0, lm_color.1, lm_color.2);
                    }
                }
                if let Some(to) = last_move_to {
                    if to == square {
                        let lm_color = if is_light {
                            BOARD_LAST_MOVE_LIGHT
                        } else {
                            BOARD_LAST_MOVE_DARK
                        };
                        bg = RtColor::Rgb(lm_color.0, lm_color.1, lm_color.2);
                    }
                }

                // Check highlight (crimson on king).
                if in_check {
                    if let Some(king_sq) = find_king_square(model, square) {
                        if king_sq == square {
                            bg = RtColor::Rgb(BOARD_CHECK.0, BOARD_CHECK.1, BOARD_CHECK.2);
                        }
                    }
                }

                // Selection highlight (amber).
                if let Some(sel) = selection {
                    if sel == square {
                        bg = RtColor::Rgb(BOARD_SELECTED.0, BOARD_SELECTED.1, BOARD_SELECTED.2);
                    }
                }

                // Cursor highlight (gold).
                if Some(square) == Some(cursor) {
                    bg = RtColor::Rgb(BOARD_CURSOR.0, BOARD_CURSOR.1, BOARD_CURSOR.2);
                }

                // Fill cell background (3 rows x 6 cols).
                let bg_style = theme.style(Role::Bg).bg(bg);
                for dy in 0..CELL_H {
                    let row_rect = Rect {
                        x,
                        y: y + dy,
                        width: CELL_W,
                        height: 1,
                    };
                    Line::from(Span::styled(" ".repeat(CELL_W as usize), bg_style))
                        .render(row_rect, buf);
                }

                // Render piece glyph centered in tile with 1-char side margins.
                if let Some(piece) = board_piece_at(model, square) {
                    render_piece(buf, x, y, &piece, bg);
                }

                // Render legal move target on middle row.
                if legal_targets.contains(&square) {
                    let has_piece = board_piece_at(model, square).is_some();
                    let dot_color = if has_piece {
                        RtColor::Rgb(
                            BOARD_LEGAL_CAPTURE.0,
                            BOARD_LEGAL_CAPTURE.1,
                            BOARD_LEGAL_CAPTURE.2,
                        )
                    } else {
                        RtColor::Rgb(
                            BOARD_LEGAL_EMPTY.0,
                            BOARD_LEGAL_EMPTY.1,
                            BOARD_LEGAL_EMPTY.2,
                        )
                    };
                    let dot = if has_piece { "⬤" } else { "●" };
                    let dot_rect = Rect {
                        x: x + 2,
                        y: y + 1,
                        width: 2,
                        height: 1,
                    };
                    Paragraph::new(Span::styled(
                        dot,
                        theme.style(Role::Fg).fg(dot_color).bg(bg),
                    ))
                    .render(dot_rect, buf);
                }
            }

            // Right rank coordinate — centered vertically.
            let right_rect = Rect {
                x: board_x + board_w,
                y: board_y + (rank as u16) * CELL_H + 1,
                width: 2,
                height: 1,
            };
            Paragraph::new(Line::from(Span::styled(
                format!("{rank_label}"),
                theme.style(Role::Muted),
            )))
            .render(right_rect, buf);
        }

        // Bottom file coordinates — centered exactly under each column.
        for file in 0..8u8 {
            let display_file = if flipped { 7 - file } else { file };
            let ch = (b'a' + display_file) as char;
            let cx = board_x + (file as u16) * CELL_W + CELL_W / 2;
            let rect = Rect {
                x: cx,
                y: board_y + board_h,
                width: 1,
                height: 1,
            };
            Paragraph::new(Line::from(Span::styled(
                ch.to_string(),
                theme.style(Role::Muted),
            )))
            .render(rect, buf);
        }

        // Thinking indicator.
        if model.board.bot_thinking && model.board.opponent_is_bot {
            let think_txt = format!(" {} is thinking...", model.board.opponent_name);
            let think_rect = Rect {
                x: board_x,
                y: board_y + board_h + 1,
                width: inner_area.width,
                height: 1,
            };
            Paragraph::new(Line::from(Span::styled(
                think_txt,
                theme.style(Role::Accent),
            )))
            .render(think_rect, buf);
        }

        // Turn indicator.
        let turn_txt = if model.board.my_color == Some(model.board.side_to_move) {
            " Your turn "
        } else {
            " Opponent's turn "
        };
        let turn_role = if model.board.my_color == Some(model.board.side_to_move) {
            Role::Success
        } else {
            Role::Muted
        };
        let turn_rect = Rect {
            x: board_x,
            y: board_y + board_h + 2,
            width: inner_area.width,
            height: 1,
        };
        Paragraph::new(Line::from(Span::styled(turn_txt, theme.style(turn_role))))
            .render(turn_rect, buf);

        // Promotion picker hint.
        if model.board.promotion_overlay {
            let promo_txt = " [Q] Queen   [R] Rook   [B] Bishop   [N] Knight ";
            let promo_rect = Rect {
                x: board_x,
                y: board_y + board_h + 3,
                width: inner_area.width,
                height: 1,
            };
            Paragraph::new(Line::from(Span::styled(
                promo_txt,
                theme.style(Role::Accent),
            )))
            .render(promo_rect, buf);
        }
    }
}

/// Look up the piece at a square by parsing the FEN in the model.
fn board_piece_at(model: &Model, square: Square) -> Option<Piece> {
    let board = crate::chess::board::parse_fen(&model.board.fen).ok()?;
    board.piece_at(square)
}

/// Find a king on the given square (for check highlighting).
fn find_king_square(model: &Model, square: Square) -> Option<Square> {
    let board = crate::chess::board::parse_fen(&model.board.fen).ok()?;
    if let Some(piece) = board.piece_at(square) {
        if piece.kind == PieceKind::King {
            return Some(square);
        }
    }
    None
}
