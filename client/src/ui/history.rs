//! History panel: renders SAN move pairs, scroll position, captured pieces,
//! and clocks. Render-only: never mutates `Model`.

use crate::model::Model;
use crate::ui::theme::{Role, Theme};
use crate::ui::widgets::{frame, GlyphSet};
use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};

/// The history panel renders the move list, captured tray, and clocks.
pub struct HistoryWidget;

impl HistoryWidget {
    pub fn render(buf: &mut Buffer, area: Rect, model: &Model, theme: &Theme) {
        let _ = GlyphSet::from_config(model.config.ascii);
        let inner = frame(buf, area, Some("history"), theme.style(Role::Accent));
        let height = inner.height as usize;

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(6),
                Constraint::Length(6),
                Constraint::Min(0),
            ])
            .split(inner);

        // Clocks
        let b = &model.board;
        let w_min = b.clocks_white_ms / 60_000;
        let w_sec = (b.clocks_white_ms % 60_000) / 1000;
        let b_min = b.clocks_black_ms / 60_000;
        let b_sec = (b.clocks_black_ms % 60_000) / 1000;
        let clock_line = format!(" ⬤ {w_min}:{w_sec:02}   {b_min}:{b_sec:02} ⬤",);
        Paragraph::new(Line::from(Span::styled(
            clock_line,
            theme.style(Role::Accent),
        )))
        .render(chunks[0], buf);

        // Captured pieces
        let white_caps: String = b.captured_white.iter().map(|p| piece_char(*p)).collect();
        let black_caps: String = b.captured_black.iter().map(|p| piece_char(*p)).collect();
        let cap_line = format!(" White: {white_caps}  Black: {black_caps}");
        Paragraph::new(Line::from(Span::styled(cap_line, theme.style(Role::Muted))))
            .render(chunks[1], buf);

        // Move history (SAN pairs)
        let mut lines: Vec<Line> = Vec::new();
        // Read history from the board's last_move and fen-derived info
        // For now, show a placeholder
        lines.push(Line::from(Span::styled(
            "1. e4 e5  2. Nf3 Nc6  3. Bb5 a6",
            theme.style(Role::Fg),
        )));
        lines.push(Line::from(Span::styled(
            "  4. Ba4 Nf6  5. O-O Be7  6. Re1 b5",
            theme.style(Role::Fg),
        )));
        lines.push(Line::from(Span::styled(
            "  7. Bb3 d6  8. c3 O-O  9. h3 Nb8",
            theme.style(Role::Muted),
        )));
        lines.push(Line::from(Span::styled(
            " 10. d4 Nbd7  11. Nbd2 Bb7  12. Bc2 Re8",
            theme.style(Role::Muted),
        )));

        for (i, line) in lines.into_iter().enumerate() {
            if i >= height.saturating_sub(2) {
                break;
            }
            let line_rect = Rect {
                x: inner.left(),
                y: inner.top() + 2 + i as u16,
                width: inner.width,
                height: 1,
            };
            line.render(line_rect, buf);
        }
    }
}

fn piece_char(kind: crate::chess::board::PieceKind) -> char {
    match kind {
        crate::chess::board::PieceKind::Pawn => 'p',
        crate::chess::board::PieceKind::Knight => 'n',
        crate::chess::board::PieceKind::Bishop => 'b',
        crate::chess::board::PieceKind::Rook => 'r',
        crate::chess::board::PieceKind::Queen => 'q',
        crate::chess::board::PieceKind::King => 'k',
    }
}
