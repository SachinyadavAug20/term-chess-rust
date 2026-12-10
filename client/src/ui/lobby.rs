//! Minimal lobby: one centered menu card.
//! Render-only: never mutates `Model`.

use crate::model::{Model, PlayColor, CLOCKS, NO_CLOCK, OPPONENTS, PASS_AND_PLAY};
use crate::ui::theme::{Role, UiPalette};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Widget};

/// Render the lobby screen as a single centered card.
pub fn render(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette) {
    // Centered card: width 54, height 18.
    let card_w = u16::min(54, area.width.saturating_sub(2));
    let card_h = u16::min(18, area.height.saturating_sub(2));
    let card = Rect {
        x: area.left() + (area.width.saturating_sub(card_w)) / 2,
        y: area.top() + (area.height.saturating_sub(card_h)) / 2,
        width: card_w,
        height: card_h,
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.style(Role::Border))
        .title(Span::styled(
            " TERMCHESS ",
            theme.style(Role::Accent).add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(card);
    block.render(card, buf);

    // Header row: TERMCHESS (left, bold amber) + status (right, muted).
    let status = match model.conn {
        crate::model::ConnStatus::Offline => "offline",
        crate::model::ConnStatus::Connecting => "connecting...",
        crate::model::ConnStatus::Disconnected => "disconnected",
        crate::model::ConnStatus::Online { .. } => "online",
    };
    let pad = (inner.width as usize)
        .saturating_sub(2)
        .saturating_sub(8 + status.len());
    let header = Line::from(vec![
        Span::styled(
            "TERMCHESS",
            theme.style(Role::Accent).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" ".repeat(pad), theme.style(Role::Muted)),
        Span::styled(status, theme.style(Role::Muted)),
    ]);
    header.render(
        Rect {
            x: inner.left(),
            y: inner.top(),
            width: inner.width,
            height: 1,
        },
        buf,
    );

    let lobby = &model.lobby;

    // Opponent list: 6 legends + Pass & Play.
    let list_top = inner.top() + 2;
    let mut yy = list_top;
    for (i, (_, name, elo)) in OPPONENTS.iter().enumerate() {
        if yy >= inner.bottom() {
            break;
        }
        let elo_str = elo.to_string();
        let selected = i == lobby.selected;
        let prefix = if selected { "▸ " } else { "  " };
        let name_col = format!("{prefix}{name}");
        let gap = (inner.width as usize)
            .saturating_sub(2)
            .saturating_sub(name_col.len() + 2 + elo_str.len());
        let line = if selected {
            Line::from(vec![
                Span::styled(
                    name_col,
                    theme.style(Role::Accent).add_modifier(Modifier::BOLD),
                ),
                Span::styled(" ".repeat(gap), theme.style(Role::Muted)),
                Span::styled(
                    elo_str,
                    theme.style(Role::Accent).add_modifier(Modifier::BOLD),
                ),
            ])
        } else {
            Line::from(vec![
                Span::styled(name_col, theme.style(Role::Fg)),
                Span::styled(" ".repeat(gap), theme.style(Role::Muted)),
                Span::styled(elo_str, theme.style(Role::Muted)),
            ])
        };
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
    if yy < inner.bottom() {
        let selected = lobby.selected == PASS_AND_PLAY;
        let name = "Pass & Play (2P Local)";
        let elo = "—";
        let prefix = if selected { "▸ " } else { "  " };
        let name_col = format!("{prefix}{name}");
        let gap = (inner.width as usize)
            .saturating_sub(2)
            .saturating_sub(name_col.len() + 2 + elo.len());
        let line = if selected {
            Line::from(vec![
                Span::styled(
                    name_col,
                    theme.style(Role::Accent).add_modifier(Modifier::BOLD),
                ),
                Span::styled(" ".repeat(gap), theme.style(Role::Muted)),
                Span::styled(elo, theme.style(Role::Accent).add_modifier(Modifier::BOLD)),
            ])
        } else {
            Line::from(vec![
                Span::styled(name_col, theme.style(Role::Fg)),
                Span::styled(" ".repeat(gap), theme.style(Role::Muted)),
                Span::styled(elo, theme.style(Role::Muted)),
            ])
        };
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

    // 1 blank line separator.
    let mut yy = yy + 1;

    // Side setting row.
    let side_label = match lobby.side {
        PlayColor::White => "White",
        PlayColor::Random => "Random",
        PlayColor::Black => "Black",
    };
    let side_row = Line::from(vec![
        Span::styled("Side:  ", theme.style(Role::Secondary)),
        Span::styled(
            format!(" [ {side_label} ] "),
            theme.style(Role::Fg).add_modifier(Modifier::BOLD),
        ),
    ]);
    if yy < inner.bottom() {
        side_row.render(
            Rect {
                x: inner.left(),
                y: yy,
                width: inner.width,
                height: 1,
            },
            buf,
        );
    }
    yy += 1;

    // Clock setting row.
    let clock_label = if lobby.clock_idx == NO_CLOCK {
        "None".to_string()
    } else {
        let tc = CLOCKS[lobby.clock_idx].clone();
        format!("{}s", tc.initial_ms / 60_000)
    };
    let clock_row = Line::from(vec![
        Span::styled("Clock: ", theme.style(Role::Secondary)),
        Span::styled(
            format!(" [ {clock_label} ] "),
            theme.style(Role::Fg).add_modifier(Modifier::BOLD),
        ),
    ]);
    if yy < inner.bottom() {
        clock_row.render(
            Rect {
                x: inner.left(),
                y: yy,
                width: inner.width,
                height: 1,
            },
            buf,
        );
    }

    // Bottom action line.
    let action_y = inner.bottom().saturating_sub(1);
    let action = Line::from(vec![
        Span::styled(
            "[ Enter ] Start Game",
            theme.style(Role::Accent).add_modifier(Modifier::BOLD),
        ),
        Span::styled("   ", theme.style(Role::Muted)),
        Span::styled("[q] Quit", theme.style(Role::Muted)),
    ]);
    action.render(
        Rect {
            x: inner.left(),
            y: action_y,
            width: inner.width,
            height: 1,
        },
        buf,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ColorChoice, Config};
    use crate::model::Model;
    use crate::ui::theme::UiPalette;
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;

    fn test_model() -> Model {
        let mut model = Model::new(Config {
            server_url: "ws://127.0.0.1:8080/ws".into(),
            username: "alice".into(),
            url_source: crate::config::UrlSource::Default,
            ascii: false,
            color: ColorChoice::Never,
            piece_style: crate::config::PieceStyle::Pixel,
            version: "0.1.0".into(),
            manual_connect: false,
            offline: true,
            reduced_motion: false,
            engine: None,
        });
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

    fn render_buf(model: &Model, w: u16, h: u16) -> Buffer {
        let rect = Rect {
            x: 0,
            y: 0,
            width: w,
            height: h,
        };
        let mut buf = Buffer::empty(rect);
        let theme = UiPalette::mono();
        render(&mut buf, rect, model, &theme);
        buf
    }

    fn buf_text(buf: &Buffer) -> String {
        let area = buf.area();
        (0..area.height)
            .flat_map(|y| {
                let bc = buf.clone();
                (0..area.width).map(move |x| bc[(x, y)].symbol().to_string())
            })
            .collect()
    }

    #[test]
    fn lobby_renders_at_80x24() {
        let model = test_model();
        let buf = render_buf(&model, 80, 24);
        let text = buf_text(&buf);
        assert!(text.contains("TERMCHESS"), "title missing: {text}");
        assert!(text.contains("offline"), "status missing: {text}");
    }

    #[test]
    fn lobby_renders_at_120x40() {
        let model = test_model();
        let buf = render_buf(&model, 120, 40);
        let text = buf_text(&buf);
        assert!(text.contains("TERMCHESS"));
        assert!(text.contains("Magnus Carlsen"), "carlsen missing: {text}");
        assert!(
            text.contains("Pass & Play (2P Local)"),
            "pass & play missing: {text}"
        );
    }

    #[test]
    fn lobby_all_opponents_present() {
        let model = test_model();
        let buf = render_buf(&model, 120, 40);
        let text = buf_text(&buf);
        for (_, name, _) in OPPONENTS {
            assert!(text.contains(name), "missing {name}: {text}");
        }
        assert!(text.contains("Pass & Play (2P Local)"));
        // No glued name+ELO.
        assert!(
            !text.contains("Carlsen2850") && !text.contains("MikhailTal2790"),
            "glued name+ELO: {text}"
        );
    }

    #[test]
    fn lobby_no_online_clutter() {
        let model = test_model();
        let buf = render_buf(&model, 120, 40);
        let text = buf_text(&buf);
        assert!(!text.contains("Quick Match"));
        assert!(!text.contains("Friend Room"));
        assert!(!text.contains("Browser"));
        assert!(!text.contains("Coming Soon"));
        assert!(!text.contains("inspector"));
        assert!(!text.contains("dossier"));
    }

    #[test]
    fn lobby_settings_and_action_row() {
        let model = test_model();
        let buf = render_buf(&model, 120, 40);
        let text = buf_text(&buf);
        assert!(text.contains("Side:"), "side row missing: {text}");
        assert!(text.contains("[ White ]"), "white side missing: {text}");
        assert!(text.contains("Clock:"), "clock row missing: {text}");
        assert!(text.contains("[ 3s ]"), "3s clock missing: {text}");
        assert!(
            text.contains("[ Enter ] Start Game"),
            "start action missing: {text}"
        );
        assert!(text.contains("[q] Quit"), "quit action missing: {text}");
    }
}
