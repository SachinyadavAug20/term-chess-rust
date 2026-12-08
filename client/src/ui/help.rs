//! Help overlay widget listing key bindings.

use crate::ui::theme::{Role, UiPalette};
use crate::ui::widgets::{frame, wrap};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};

pub struct HelpOverlay;

impl HelpOverlay {
    pub fn render(buf: &mut Buffer, area: Rect, theme: &UiPalette) {
        let inner = frame(buf, area, Some("help"), theme.style(Role::Accent));
        let width = inner.width as usize;
        let mut lines: Vec<Line> = Vec::new();
        lines.push(Line::from(Span::styled(
            "Key bindings",
            theme.style(Role::Accent),
        )));
        lines.push(Line::from(""));
        let bindings = [
            ("Tab", "board ↔ chat focus"),
            ("hjkl / arrows", "move cursor (clamped)"),
            ("HJKL", "jump 4 squares"),
            ("Enter", "select / move / send chat"),
            ("f", "flip board orientation"),
            (":", "command palette"),
            ("q", "resign / quit confirm"),
            ("r", "rematch (game over)"),
            ("l", "lobby (game over)"),
            ("Esc", "cancel / return"),
        ];
        for (key, desc) in bindings {
            lines.push(Line::from(vec![
                Span::styled(format!("{key:<14}"), theme.style(Role::Highlight)),
                Span::styled(format!("  {desc}"), theme.style(Role::Fg)),
            ]));
        }
        lines.push(Line::from(""));
        let hint = "Press any key to close";
        for line in wrap(hint, width.saturating_sub(2)) {
            lines.push(Line::from(Span::styled(line, theme.style(Role::Muted))));
        }
        let text: ratatui::text::Text = lines.into_iter().collect();
        Paragraph::new(text).render(inner, buf);
    }
}
