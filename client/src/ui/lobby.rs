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

    // Menu rows — each item is its own Line inside ONE Paragraph so they
    // never overlap.
    if lobby.legend_picker_open {
        // Legend picker: list champions with j/k selection, h/l colour, Enter start.
        let mut lines: Vec<Line> = Vec::with_capacity(crate::model::LEGENDS.len());
        for (i, (_id, name, tag)) in crate::model::LEGENDS.iter().enumerate() {
            let selected = lobby.legend_idx == i;
            let prefix = if selected { "▸ " } else { "  " };
            let body = format!("{} {}  {}", prefix, name, tag);
            lines.push(Line::from(Span::styled(
                body,
                theme.style(if selected { Role::Highlight } else { Role::Fg }),
            )));
        }
        Paragraph::new(lines).render(chunks[1], buf);
        let hint = Line::from(Span::styled(
            " j/k pick · h/l colour · Enter start · Esc close",
            theme.style(Role::Muted),
        ));
        Paragraph::new(hint).render(chunks[2], buf);
    } else {
        let tc = lobby.time_control();
        let mins = tc.initial_ms / 60_000;
        let inc = tc.increment_ms / 1000;
        let mut lines: Vec<Line> = Vec::with_capacity(LOBBY_ROWS.len());
        for (i, row) in LOBBY_ROWS.iter().enumerate() {
            let selected = lobby.selected == i;
            let prefix = if selected { "▸ " } else { "  " };
            let body = match i {
                0 => {
                    let mut s = format!(
                        "{} {} {mins}m+{inc}s  rated: {}",
                        prefix,
                        row,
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
            lines.push(Line::from(Span::styled(
                body,
                theme.style(if selected { Role::Highlight } else { Role::Fg }),
            )));
        }
        Paragraph::new(lines).render(chunks[1], buf);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ColorChoice, Config};
    use crate::model::{Model, Screen};
    use crate::ui::theme::Theme;
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;

    fn test_model() -> Model {
        let mut model = Model::new(Config {
            server_url: "ws://127.0.0.1:8080/ws".into(),
            username: "alice".into(),
            url_source: crate::config::UrlSource::Default,
            ascii: false,
            color: ColorChoice::Never,
            version: "0.1.0".into(),
            manual_connect: false,
        });
        model.screen = Screen::Lobby;
        model.lobby.rating = 1200;
        model.user = Some(crate::protocol::User {
            user_id: "u1".into(),
            username: "alice".into(),
            rating: 1200,
            games_played: 10,
            wins: 5,
            losses: 3,
            draws: 2,
            is_bot: false,
            legend_id: String::new(),
            style_tag: String::new(),
        });
        model
    }

    #[test]
    fn lobby_menu_items_on_distinct_rows() {
        let model = test_model();
        let area = Rect::new(0, 0, 80, 24);
        let mut buf = Buffer::empty(area);
        let theme = Theme::mono();
        render(&mut buf, area, &model, &theme, 0);

        // Find the row (y) of each menu item by reconstructing line text.
        let line_at = |y: u16| -> String {
            (0..area.width)
                .map(|x| buf[(x, y)].symbol().to_string())
                .collect()
        };
        let row_of = |label: &str| -> Option<u16> {
            (0..area.height).find(|&y| line_at(y).contains(label))
        };

        let qm = row_of("Quick Match");
        let create = row_of("Create Friend Room");
        let join = row_of("Join Friend Room");
        let legend = row_of("Play vs Legend");

        assert!(qm.is_some(), "Quick Match not found in buffer");
        assert!(create.is_some(), "Create Friend Room not found in buffer");
        assert!(join.is_some(), "Join Friend Room not found in buffer");
        assert!(legend.is_some(), "Play vs Legend not found in buffer");

        // LOBBY_ROWS order: Quick Match, Create Friend Room, Join Friend Room,
        // Play vs Legend. They must render on strictly increasing rows.
        let rows = [qm.unwrap(), create.unwrap(), join.unwrap(), legend.unwrap()];
        for w in rows.windows(2) {
            assert!(
                w[0] < w[1],
                "menu items overlap: row {} vs row {}",
                w[0],
                w[1]
            );
        }
    }

    #[test]
    fn lobby_buffer_has_no_garbled_overlap() {
        let model = test_model();
        let area = Rect::new(0, 0, 80, 24);
        let mut buf = Buffer::empty(area);
        let theme = Theme::mono();
        render(&mut buf, area, &model, &theme, 0);

        let buf_clone = buf.clone();
        let full: String = (0..area.height)
            .flat_map(|y| {
                let bc = buf_clone.clone();
                (0..area.width).map(move |x| bc[(x, y)].symbol().to_string())
            })
            .collect();
        assert!(
            !full.contains("Legendomom"),
            "buffer contains garbled overlap text: {full}"
        );
    }

    #[test]
    fn lobby_header_shows_authenticated_user() {
        let model = test_model();
        let area = Rect::new(0, 0, 80, 24);
        let mut buf = Buffer::empty(area);
        let theme = Theme::mono();
        render(&mut buf, area, &model, &theme, 0);

        let buf_clone = buf.clone();
        let full: String = (0..area.height)
            .flat_map(|y| {
                let bc = buf_clone.clone();
                (0..area.width).map(move |x| bc[(x, y)].symbol().to_string())
            })
            .collect();
        assert!(
            full.contains("alice"),
            "header should show username 'alice', got: {full}"
        );
        assert!(
            full.contains("1200"),
            "header should show rating '1200', got: {full}"
        );
    }
}
