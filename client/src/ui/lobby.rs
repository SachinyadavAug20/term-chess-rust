//! Lobby screen widget: rating/W-L-D, quick match, friend room, queue.
//! Render-only: never mutates `Model`.

use crate::model::Model;
use crate::ui::theme::{Role, Theme};
use crate::ui::widgets::{frame, GlyphSet};
use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};

const LOBBY_ROWS: &[&str] = &[
    "Quick Match",
    "Create Friend Room",
    "Join Friend Room",
    "Play vs Legend",
];

/// Render the lobby screen.
pub fn render(buf: &mut Buffer, area: Rect, model: &Model, theme: &Theme, tick: u64) {
    let lobby = &model.lobby;
    let inner = frame(buf, area, Some("lobby"), theme.style(Role::Accent));

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(4),
            Constraint::Length(if lobby.legend_picker_open {
                crate::model::LEGENDS.len() as u16 * 3
            } else {
                LOBBY_ROWS.len() as u16 * 3
            }),
            Constraint::Length(3),
            Constraint::Min(0),
        ])
        .split(inner);

    // Header: username + rating + W-L-D + live matches.
    let username = model
        .user
        .as_ref()
        .map(|u| u.username.as_str())
        .unwrap_or("guest");
    let header = vec![
        Line::from(vec![
            Span::styled(
                format!(" {}  {}  {}", username, lobby.rating, lobby.wld()),
                theme.style(Role::Fg),
            ),
            Span::styled(
                format!("  live: {}", lobby.live_matches),
                theme.style(Role::Muted),
            ),
        ]),
        Line::from(Span::styled(
            " j/k move · h/l time control · r rated · Enter select · c room · / join · ? help · q quit",
            theme.style(Role::Muted),
        )),
    ];
    Paragraph::new(header).render(chunks[0], buf);

    // Menu rows.
    if lobby.legend_picker_open {
        // Legend picker: list champions with j/k selection, h/l colour, Enter start.
        for (i, (_id, name, tag)) in crate::model::LEGENDS.iter().enumerate() {
            let selected = lobby.legend_idx == i;
            let prefix = if selected { "▸ " } else { "  " };
            let body = format!("{} {}  {}", prefix, name, tag);
            Paragraph::new(Line::from(Span::styled(
                body,
                theme.style(if selected { Role::Highlight } else { Role::Fg }),
            )))
            .render(chunks[1], buf);
        }
        let hint = Line::from(Span::styled(
            " j/k pick · h/l colour · Enter start · Esc close",
            theme.style(Role::Muted),
        ));
        Paragraph::new(hint).render(chunks[2], buf);
    } else {
        let tc = lobby.time_control();
        let mins = tc.initial_ms / 60_000;
        let inc = tc.increment_ms / 1000;
        for (i, row) in LOBBY_ROWS.iter().enumerate() {
            let selected = lobby.selected == i;
            let prefix = if selected { "▸ " } else { "  " };
            let body = match i {
                0 => {
                    let mut s = format!(
                        "{} {mins}m+{inc}s  rated: {}",
                        prefix,
                        if lobby.rated { "on" } else { "off" }
                    );
                    if lobby.queued {
                        s.push_str(&format!(
                            "  queueing {}s {}",
                            lobby.queue_elapsed_ms / 1000,
                            GlyphSet::Unicode.spinner(tick)
                        ));
                    } else {
                        s.push_str("  idle");
                    }
                    s
                }
                1 => {
                    if let Some(room) = &lobby.friend_room {
                        format!("{} {}  code: {}", prefix, row, room.code)
                    } else {
                        format!("{} {}", prefix, row)
                    }
                }
                2 => {
                    if lobby.join_input {
                        format!("{} {} >{}", prefix, row, lobby.join_code)
                    } else if let Some(room) = &lobby.friend_room {
                        format!("{} {}  (your room: {})", prefix, row, room.code)
                    } else {
                        format!("{} {}", prefix, row)
                    }
                }
                3 => format!("{} {}", prefix, row),
                _ => row.to_string(),
            };
            Paragraph::new(Line::from(Span::styled(
                body,
                theme.style(if selected { Role::Highlight } else { Role::Fg }),
            )))
            .render(chunks[1], buf);
        }
    }

    // Bottom: disconnected banner + join hint.
    let mut bottom: Vec<Line> = Vec::new();
    if lobby.disconnected {
        let mut banner = "disconnected".to_string();
        if let Some(ms) = lobby.retry_countdown_ms {
            banner.push_str(&format!(" retry in {}s", ms / 1000));
        }
        bottom.push(Line::from(Span::styled(banner, theme.style(Role::Error))));
    }
    let hint = if lobby.join_input {
        "Enter join · Esc cancel"
    } else {
        "Enter select · / join code"
    };
    bottom.push(Line::from(Span::styled(hint, theme.style(Role::Muted))));
    if !bottom.is_empty() {
        Paragraph::new(bottom).render(chunks[2], buf);
    }

    // Quit confirm overlay.
    if model.screen == crate::model::Screen::Lobby && lobby.show_quit_confirm {
        render_confirm(buf, inner, theme, "quit?", "y = yes  n = no");
    }

    // Help overlay.
    if lobby.show_help || model.show_help {
        super::help::HelpOverlay::render(buf, area, theme);
    }
}

fn render_confirm(buf: &mut Buffer, area: Rect, theme: &Theme, title: &str, hint: &str) {
    let inner = frame(buf, area, Some(title), theme.style(Role::Warn));
    let text = vec![
        Line::from(""),
        Line::from(Span::styled(hint, theme.style(Role::Fg))),
        Line::from(""),
    ];
    Paragraph::new(text).render(inner, buf);
}
