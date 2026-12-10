//! Full-screen help view listing the real, active key bindings.
//! Render-only: never mutates `Model`.

use crate::ui::theme::{Role, UiPalette};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Paragraph, Widget};

/// Render a clean, centered help card that replaces the board entirely.
pub fn render_help(buf: &mut Buffer, area: Rect, theme: &UiPalette) {
    let card_w = u16::min(52, area.width.saturating_sub(2));
    let card_h = u16::min(16, area.height.saturating_sub(2));
    let card = Rect {
        x: area.left() + (area.width.saturating_sub(card_w)) / 2,
        y: area.top() + (area.height.saturating_sub(card_h)) / 2,
        width: card_w,
        height: card_h,
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.style(Role::Accent))
        .title(Span::styled(
            " help ",
            theme.style(Role::Accent).add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(card);
    block.render(card, buf);

    let key = theme.style(Role::Accent).add_modifier(Modifier::BOLD);
    let label = theme.style(Role::Fg);
    let hint = theme.style(Role::Muted);

    let bindings: &[(&str, &str)] = &[
        ("[Click/Arrows]", "move / select"),
        ("[a-h][1-8]", "type destination square"),
        ("[Tab]", "cycle legal target"),
        ("[Enter]", "confirm move / select"),
        ("[v]", "cycle piece art (hd · pixel · unicode)"),
        ("[s]", "cycle board skin"),
        ("[f]", "flip board"),
        ("[^R]", "resign (live game)"),
        ("[?]", "toggle this help"),
        ("[q]", "quit (confirm in match)"),
        ("[r]", "rematch  [m] menu (game over)"),
        ("[y/n]", "resign confirm (when prompted)"),
        ("[Q/R/B/N]", "promote pawn (when prompted)"),
    ];

    let mut lines: Vec<Line> = Vec::new();
    lines.push(Line::from(""));
    for (k, desc) in bindings {
        lines.push(Line::from(vec![
            Span::styled(format!("{k:<16}"), key),
            Span::styled(format!("  {desc}"), label),
        ]));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled("Press ? or Esc to close", hint)));

    let mut yy = inner.top();
    for line in lines {
        if yy >= inner.bottom() {
            break;
        }
        line.render(
            Rect {
                x: inner.left(),
                y: yy,
                width: inner.width,
                height: 1,
            },
            buf,
        );
        yy += 1;
    }
    let _ = Paragraph::new("");
}
