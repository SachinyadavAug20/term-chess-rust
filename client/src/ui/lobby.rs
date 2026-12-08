//! Lobby screen widget: centered card layout, minimal header, 4-item menu.
//! Render-only: never mutates `Model`.

use crate::model::{LobbyItem, Model};
use crate::ui::theme::{Role, Theme, LEGEND_COLORS};
use crate::ui::widgets::GlyphSet;
use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::Color;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Widget};

/// Render the lobby screen as a centered card.
pub fn render(buf: &mut Buffer, area: Rect, model: &Model, theme: &Theme, tick: u64) {
    let lobby = &model.lobby;
    let menu_height = if lobby.legend_picker_open {
        crate::model::LEGENDS.len() as u16
    } else {
        4
    };

    // Card dimensions: centered, ~52 chars wide.
    let card_w = u16::min(52, area.width.saturating_sub(4));
    let card_x = area.left() + (area.width.saturating_sub(card_w)) / 2;
    let card_y = area.top() + 1;
    let card_h = area.height.saturating_sub(2);

    let card_rect = Rect {
        x: card_x,
        y: card_y,
        width: card_w,
        height: card_h,
    };
    let card_inner = Block::default()
        .borders(Borders::ALL)
        .border_style(theme.style(Role::Border))
        .title(Span::styled(" termchess ", theme.style(Role::Accent)))
        .title_style(theme.style(Role::Accent));
    let inner = card_inner.inner(card_rect);
    card_inner.render(card_rect, buf);

    // Vertical chunks inside card: header, menu, footer.
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(menu_height),
            Constraint::Length(1),
        ])
        .split(inner);

    // Header: username · rating · status
    let username = model
        .user
        .as_ref()
        .map(|u| u.username.as_str())
        .unwrap_or("guest");
    let status = if model.config.offline {
        " ● offline".to_string()
    } else {
        " ● online".to_string()
    };
    let header = Line::from(vec![
        Span::styled(
            format!(" {} · {} ", username, lobby.rating),
            theme.style(Role::Fg),
        ),
        Span::styled(&status, theme.style(Role::Success)),
    ]);
    Paragraph::new(header).render(chunks[0], buf);

    // Error banner inside card (rendered above menu when present).
    if let Some(err) = &lobby.error {
        let err_rect = Rect {
            x: chunks[1].left(),
            y: chunks[1].top(),
            width: chunks[1].width,
            height: 1,
        };
        let err_line = Line::from(Span::styled(
            format!(" error: {err} "),
            theme.style(Role::Error),
        ));
        let _clear = Clear;
        err_line.render(err_rect, buf);
    }

    // Menu rows.
    let menu_area = if lobby.error.is_some() {
        Rect {
            x: chunks[1].left(),
            y: chunks[1].top() + 1,
            width: chunks[1].width,
            height: chunks[1].height.saturating_sub(1),
        }
    } else {
        chunks[1]
    };
    if lobby.legend_picker_open {
        let mut lines: Vec<Line> = Vec::with_capacity(crate::model::LEGENDS.len());
        for (i, (_id, name, tag)) in crate::model::LEGENDS.iter().enumerate() {
            let selected = lobby.legend_idx == i;
            let prefix = if selected { "▸ " } else { "  " };
            let color = Color::Rgb(
                LEGEND_COLORS[i % 6].0,
                LEGEND_COLORS[i % 6].1,
                LEGEND_COLORS[i % 6].2,
            );
            let body = format!("{} {}  {}", prefix, name, tag);
            let style = if selected {
                theme
                    .style(Role::Highlight)
                    .bg(Color::Rgb(0x2A, 0x2A, 0x33))
            } else {
                theme.style(Role::Fg).fg(color)
            };
            lines.push(Line::from(Span::styled(body, style)));
        }
        Paragraph::new(lines).render(menu_area, buf);
    } else {
        let tc = lobby.time_control();
        let mins = tc.initial_ms / 60_000;
        let inc = tc.increment_ms / 1000;
        let mut lines: Vec<Line> = Vec::with_capacity(4);
        for item in LobbyItem::ALL {
            let selected = lobby.selected == item;
            let prefix = if selected { "▸ " } else { "  " };
            let body = match item {
                LobbyItem::QuickMatch => {
                    let mut s = format!("{} {} {mins}m+{inc}s  rated", prefix, item.label());
                    if !lobby.rated {
                        s.push_str(" · unrated");
                    }
                    if lobby.queued {
                        s.push_str(&format!(
                            "  Searching... {}",
                            GlyphSet::Unicode.spinner(tick)
                        ));
                    } else {
                        s.push_str("  idle");
                    }
                    s
                }
                LobbyItem::PlayVsLegend => {
                    format!("{} {}", prefix, item.label())
                }
                LobbyItem::CreateFriendRoom => {
                    if let Some(room) = &lobby.friend_room {
                        format!("{} {}  (room: {})", prefix, item.label(), room.code)
                    } else {
                        format!("{} {}", prefix, item.label())
                    }
                }
                LobbyItem::JoinFriendRoom => {
                    if lobby.join_input {
                        format!("{} {} >{}", prefix, item.label(), lobby.join_code)
                    } else {
                        format!("{} {}", prefix, item.label())
                    }
                }
            };
            let style = if selected {
                theme
                    .style(Role::Highlight)
                    .bg(Color::Rgb(0x2A, 0x2A, 0x33))
            } else {
                theme.style(Role::Fg)
            };
            lines.push(Line::from(Span::styled(body, style)));
        }
        Paragraph::new(lines).render(menu_area, buf);
    }

    // Footer hint.
    let hint = if lobby.join_input {
        " Enter join · Esc cancel"
    } else if lobby.disconnected {
        " disconnected · retrying · Play vs Legend → offline bot · Esc"
    } else {
        " j/k or ↑↓ move · Enter select · ? help · q quit"
    };
    let hint_line = Line::from(Span::styled(hint, theme.style(Role::Muted)));
    Paragraph::new(hint_line).render(chunks[2], buf);

    // Clear error on next user action is handled in update.rs via ClearError.
    // Quit confirm overlay.
    if model.screen == crate::model::Screen::Lobby && lobby.show_quit_confirm {
        render_confirm(buf, area, theme, "quit?", "y = yes  n = no");
    }

    // Help overlay.
    if lobby.show_help || model.show_help {
        super::help::HelpOverlay::render(buf, area, theme);
    }
}

fn render_confirm(buf: &mut Buffer, area: Rect, theme: &Theme, title: &str, hint: &str) {
    let w = u16::min(32, area.width.saturating_sub(2));
    let x = area.left() + (area.width.saturating_sub(w)) / 2;
    let y = area.top() + area.height / 3;
    let rect = Rect {
        x,
        y,
        width: w,
        height: 6,
    };
    let inner = crate::ui::widgets::frame(buf, rect, Some(title), theme.style(Role::Warn));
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
            piece_style: crate::config::PieceStyle::Block,
            version: "0.1.0".into(),
            manual_connect: false,
            offline: false,
            engine: None,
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

        let line_at = |y: u16| -> String {
            (0..area.width)
                .map(|x| buf[(x, y)].symbol().to_string())
                .collect()
        };
        let row_of =
            |label: &str| -> Option<u16> { (0..area.height).find(|&y| line_at(y).contains(label)) };

        let qm = row_of("Quick Match");
        let legend = row_of("Play vs Legend");
        let create = row_of("Create Friend Room");
        let join = row_of("Join Friend Room");

        assert!(qm.is_some(), "Quick Match not found in buffer");
        assert!(legend.is_some(), "Play vs Legend not found in buffer");
        assert!(create.is_some(), "Create Friend Room not found in buffer");
        assert!(join.is_some(), "Join Friend Room not found in buffer");

        let rows = [qm.unwrap(), legend.unwrap(), create.unwrap(), join.unwrap()];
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

    #[test]
    fn lobby_play_vs_legend_has_no_room_code() {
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
        // "code:" should not appear next to Play vs Legend.
        assert!(
            !full.contains("code:"),
            "Play vs Legend should not show room code, got: {full}"
        );
    }
}
