//! Status bar widget: one-line match footer with keycap hints.
//! Render-only: never mutates `Model`.

use crate::model::{ConnStatus, Model, Screen};
use crate::ui::theme::{Role, UiPalette};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};

/// Render the status bar at the bottom of the screen.
pub fn render(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette, _tick: u64) {
    let line = match model.screen {
        Screen::Connect => Line::from(vec![
            Span::styled(" ● connect  ", theme.style(Role::Muted)),
            Span::styled("Enter connect · q quit · ? help", theme.style(Role::Muted)),
        ]),
        Screen::Lobby => render_lobby_footer(model, theme),
        Screen::Match => render_match_footer(model, theme),
    };
    Paragraph::new(line).render(area, buf);
}

/// Lobby footer hints.
fn render_lobby_footer(model: &Model, theme: &UiPalette) -> Line<'static> {
    let hints = "[↑/↓] Opponent  [←/→] Side  [t] Clock  [Enter] Start  [v] Art  [s] Skin  [f] Flip  [?] Help  [q] Quit";
    let mut spans: Vec<Span<'static>> = conn_pill(model, theme).into_iter().collect();
    spans.push(Span::styled("   ", theme.style(Role::Muted)));
    spans.push(Span::styled(hints, theme.style(Role::Secondary)));
    Line::from(spans)
}

/// Match footer — bold amber keys with muted gray labels.
pub(crate) fn render_match_footer(model: &Model, theme: &UiPalette) -> Line<'static> {
    let prefix = if model.config.offline {
        "● offline  "
    } else {
        match &model.conn {
            ConnStatus::Online { .. } => "● online  ",
            ConnStatus::Connecting => "  connecting...  ",
            ConnStatus::Disconnected => "  ○ disconnected  ",
            ConnStatus::Offline => "● offline  ",
        }
    };
    let key = theme.style(Role::Accent).add_modifier(Modifier::BOLD);
    let label = theme.style(Role::Muted);
    let gap = || Span::styled("  ", label);
    let mut spans: Vec<Span> = vec![Span::styled(prefix, label)];
    spans.push(Span::styled("[Click/Arrows]", key));
    spans.push(Span::styled(" Move", label));
    spans.push(gap());
    spans.push(Span::styled("[a-h/1-8]", key));
    spans.push(Span::styled(" Square", label));
    spans.push(gap());
    spans.push(Span::styled("[v]", key));
    spans.push(Span::styled(" Art", label));
    spans.push(gap());
    spans.push(Span::styled("[s]", key));
    spans.push(Span::styled(" Skin", label));
    spans.push(gap());
    spans.push(Span::styled("[f]", key));
    spans.push(Span::styled(" Flip", label));
    spans.push(gap());
    spans.push(Span::styled("[^R]", key));
    spans.push(Span::styled(" Resign", label));
    spans.push(gap());
    spans.push(Span::styled("[?]", key));
    spans.push(Span::styled(" Help", label));
    Line::from(spans)
}

/// Connection badge.
fn conn_pill(model: &Model, theme: &UiPalette) -> Line<'static> {
    let (text, style) = match &model.conn {
        ConnStatus::Online { username, rating } => (
            format!("● Online  {username} · ELO {rating}"),
            theme.style(Role::Success),
        ),
        ConnStatus::Offline => ("○ Offline Mode".to_string(), theme.style(Role::Muted)),
        ConnStatus::Connecting => ("  connecting...  ".to_string(), theme.style(Role::Warn)),
        ConnStatus::Disconnected => ("  ○ disconnected  ".to_string(), theme.style(Role::Muted)),
    };
    Line::from(Span::styled(text, style))
}

/// Format a clock value (ms) as `MM:SS`.
pub(crate) fn format_clock(ms: i32) -> String {
    let total = ms.max(0) / 1000;
    let m = total / 60;
    let s = total % 60;
    format!("{m:02}:{s:02}")
}
