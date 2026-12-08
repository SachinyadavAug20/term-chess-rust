//! Status bar widget: single-line footer with per-screen key hints and
//! connection state. Render-only: never mutates `Model`.

use crate::model::{ConnState, Model, Screen};
use crate::ui::theme::{Role, Theme};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};

/// Render the status bar at the bottom of the screen.
pub fn render(buf: &mut Buffer, area: Rect, model: &Model, theme: &Theme, _tick: u64) {
    let line = match model.screen {
        Screen::Connect => Line::from(vec![
            Span::styled(" ● connect  ", theme.style(Role::Muted)),
            Span::styled("Enter connect · q quit · ? help", theme.style(Role::Muted)),
        ]),
        Screen::Lobby => {
            let hints = if model.lobby.join_input {
                "Enter join · Esc cancel · ? help"
            } else {
                "j/k or ↑↓ move · Enter select · ? help · q quit"
            };
            Line::from(vec![
                Span::styled(conn_prefix(model), theme.style(Role::Muted)),
                Span::styled(hints, theme.style(Role::Muted)),
            ])
        }
        Screen::Match => {
            let prefix = match model.conn {
                ConnState::Connected => " ● online  ",
                ConnState::Connecting => "  connecting...  ",
                ConnState::Reconnecting {
                    attempt,
                    retry_in_ms,
                } => {
                    let s = format!(" reconnecting #{attempt} in {}s  ", retry_in_ms / 1000);
                    return render_line(buf, area, &s, model, theme);
                }
                ConnState::Disconnected => "  ○ disconnected  ",
            };
            let prefix = if model.config.offline {
                " ● offline  "
            } else {
                prefix
            };
            Line::from(vec![
                Span::styled(prefix, theme.style(Role::Muted)),
                Span::styled(
                    "click or arrows/Enter · a-h/1-8 · Tab target · v pieces · s skin · Ctrl+R resign · ? help",
                    theme.style(Role::Muted),
                ),
            ])
        }
    };
    Paragraph::new(line).render(area, buf);
}

fn conn_prefix(model: &Model) -> String {
    if model.config.offline {
        return " ● offline  ".to_string();
    }
    match model.conn {
        ConnState::Connected => " ● online  ".to_string(),
        ConnState::Connecting => "  connecting...  ".to_string(),
        ConnState::Reconnecting {
            attempt,
            retry_in_ms,
        } => format!(" reconnecting #{attempt} in {}s  ", retry_in_ms / 1000),
        ConnState::Disconnected => "  ○ disconnected  ".to_string(),
    }
}

fn render_line(buf: &mut Buffer, area: Rect, prefix: &str, model: &Model, theme: &Theme) {
    let hints = match model.screen {
        Screen::Match => {
            "click or arrows/Enter · a-h/1-8 · Tab target · v pieces · s skin · Ctrl+R resign · ? help"
        }
        _ => "",
    };
    let line = Line::from(vec![
        Span::styled(prefix.to_string(), theme.style(Role::Muted)),
        Span::styled(hints, theme.style(Role::Muted)),
    ]);
    Paragraph::new(line).render(area, buf);
}
