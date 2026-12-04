//! History panel: compact move list.
//! Render-only: never mutates `Model`.

use crate::model::Model;
use crate::ui::theme::{Role, Theme};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::Widget;

/// The history panel renders the move list.
pub struct HistoryWidget;

impl HistoryWidget {
    pub fn render(buf: &mut Buffer, area: Rect, _model: &Model, theme: &Theme) {
        let height = area.height as usize;

        let mut lines: Vec<Line> = Vec::new();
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
            if i >= height {
                break;
            }
            let line_rect = Rect {
                x: area.left(),
                y: area.top() + i as u16,
                width: area.width,
                height: 1,
            };
            line.render(line_rect, buf);
        }
    }
}
