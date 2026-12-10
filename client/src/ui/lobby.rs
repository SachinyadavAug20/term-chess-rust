//! Minimal lobby: one centered menu card.
//! Render-only: never mutates `Model`.

use crate::model::{Model, PlayColor, NO_CLOCK};
use crate::ui::theme::{Role, UiPalette};
use ratatui::buffer::Buffer;
use ratatui::layout::{Alignment, Constraint, Direction, Flex, Layout, Rect};
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Widget};

/// Render the lobby screen as a single centered card (width 50, height 19).
pub fn render(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette) {
    let card_w = u16::min(50, area.width);
    let card_h = u16::min(19, area.height);
    // Center the card both horizontally and vertically.
    let card_area = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(card_h)])
        .flex(Flex::Center)
        .split(area)[0];
    let card_area = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(card_w)])
        .flex(Flex::Center)
        .split(Rect {
            x: area.left(),
            y: card_area.top(),
            width: area.width,
            height: card_area.height,
        })[0];

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.style(Role::Border))
        .title(Span::styled(
            " termchess ",
            theme.style(Role::Accent).add_modifier(Modifier::BOLD),
        ))
        .title_alignment(Alignment::Left);
    let inner = block.inner(card_area);
    block.render(card_area, buf);

    // Top-right "offline" pill on the title line.
    let offline_span = Span::styled("offline", theme.style(Role::Muted));
    let offline_w = offline_span.width() as u16;
    let offline_x = card_area
        .right()
        .saturating_sub(offline_w)
        .max(card_area.left());
    offline_span.render(
        Rect {
            x: offline_x,
            y: card_area.top(),
            width: offline_w,
            height: 1,
        },
        buf,
    );

    let lobby = &model.lobby;

    // Opponent & mode list (6 rows).
    let mut yy = inner.top() + 1;
    let rows: Vec<(&'static str, &'static str, bool)> = vec![
        ("Easy", "~700", false),
        ("Medium", "~1150", false),
        ("Hard", "~1600", false),
        ("Master", "~2000", false),
        ("Pass & Play", "2P local", false),
        ("Manual", "guide & jokes", false),
        ("Online Multiplayer", "coming soon", true), // dimmed
    ];

    for (i, (name, tag, dimmed)) in rows.iter().enumerate() {
        if yy >= inner.bottom() {
            break;
        }
        let selected = i == lobby.selected && !*dimmed;
        let prefix = if selected { "▸ " } else { "  " };
        let name_col = format!("{prefix}{name}");

        let gap = (inner.width as usize)
            .saturating_sub(2)
            .saturating_sub(name_col.len() + 2 + tag.len());

        let name_style = if *dimmed {
            theme.style(Role::Muted)
        } else if selected {
            theme.style(Role::Accent).add_modifier(Modifier::BOLD)
        } else {
            theme.style(Role::Fg)
        };
        let tag_style = if *dimmed {
            theme.style(Role::Muted)
        } else if selected {
            theme.style(Role::Accent).add_modifier(Modifier::BOLD)
        } else {
            theme.style(Role::Muted)
        };

        Line::from(vec![
            Span::styled(name_col, name_style),
            Span::styled(" ".repeat(gap), theme.style(Role::Muted)),
            Span::styled(*tag, tag_style),
        ])
        .render(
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

    // Subtle divider.
    yy = yy.saturating_add(1);
    if yy < inner.bottom() {
        let divider = "─".repeat(inner.width.saturating_sub(2) as usize);
        Line::from(Span::styled(
            format!(" {divider} "),
            theme.style(Role::Border),
        ))
        .render(
            Rect {
                x: inner.left(),
                y: yy,
                width: inner.width,
                height: 1,
            },
            buf,
        );
    }
    yy = yy.saturating_add(1);

    // Side setting row: [ White ] [ Random ] [ Black ], ←/→ or click.
    let side_row = render_side_row(lobby.side, theme);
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
    yy = yy.saturating_add(1);

    // Clock setting row: [ 3+0 ] [ 5+0 ] [ 10+0 ] [ Off ], `t` or click.
    let clock_row = render_clock_row(lobby.clock_idx, theme);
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
    yy = yy.saturating_add(1);

    // Bottom action row: [Enter] Play   [?] Help   [q] Quit.
    let action_y = inner.bottom().saturating_sub(1);
    if action_y >= yy && action_y < inner.bottom() {
        let action = Line::from(vec![
            Span::styled(
                "[Enter] Play",
                theme.style(Role::Accent).add_modifier(Modifier::BOLD),
            ),
            Span::styled("   ·   ", theme.style(Role::Muted)),
            Span::styled("[?] Manual", theme.style(Role::Muted)),
            Span::styled("   ·   ", theme.style(Role::Muted)),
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
}

fn render_side_row(side: PlayColor, theme: &UiPalette) -> Line<'static> {
    let bracket = |label: &str, active: bool| {
        Span::styled(
            format!(" [ {label} ] "),
            if active {
                theme.style(Role::Fg).add_modifier(Modifier::BOLD)
            } else {
                theme.style(Role::Fg)
            },
        )
    };
    Line::from(vec![
        Span::styled("Side   ", theme.style(Role::Secondary)),
        bracket("White", side == PlayColor::White),
        bracket("Random", side == PlayColor::Random),
        bracket("Black", side == PlayColor::Black),
    ])
}

fn render_clock_row(clock_idx: usize, theme: &UiPalette) -> Line<'static> {
    let clocks = &[("5+0", 0), ("10+0", 1), ("3+2", 2), ("Off", NO_CLOCK)];
    let mut spans = vec![Span::styled("Clock  ", theme.style(Role::Secondary))];
    for (label, idx) in clocks {
        let active = *idx == clock_idx;
        spans.push(Span::styled(
            format!(" [ {label} ] "),
            if active {
                theme.style(Role::Fg).add_modifier(Modifier::BOLD)
            } else {
                theme.style(Role::Fg)
            },
        ));
    }
    Line::from(spans)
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
        assert!(text.contains("termchess"), "title missing: {text}");
        assert!(text.contains("offline"), "status missing: {text}");
        assert!(text.contains("Easy"), "easy missing: {text}");
        assert!(text.contains("coming soon"), "coming soon missing: {text}");
    }

    #[test]
    fn lobby_renders_at_120x40() {
        let model = test_model();
        let buf = render_buf(&model, 120, 40);
        let text = buf_text(&buf);
        assert!(text.contains("termchess"));
        assert!(text.contains("Easy"), "easy missing: {text}");
        assert!(text.contains("Medium"), "medium missing: {text}");
        assert!(text.contains("Hard"), "hard missing: {text}");
        assert!(text.contains("Master"), "master missing: {text}");
        assert!(text.contains("Pass & Play"), "pass & play missing: {text}");
        assert!(
            text.contains("Online Multiplayer"),
            "online multiplayer missing: {text}"
        );
        assert!(text.contains("coming soon"), "coming soon missing: {text}");
    }

    #[test]
    fn lobby_all_opponents_present() {
        let model = test_model();
        let buf = render_buf(&model, 120, 40);
        let text = buf_text(&buf);
        for (_, name, _) in crate::model::OPPONENTS {
            assert!(text.contains(name), "missing {name}: {text}");
        }
        assert!(text.contains("Pass & Play"));
        assert!(text.contains("2P local"));
        // No glued name+ELO.
        assert!(
            !text.contains("Easy700") && !text.contains("Master2000"),
            "glued name+ELO: {text}"
        );
    }

    #[test]
    fn lobby_no_online_clutter() {
        let model = test_model();
        let buf = render_buf(&model, 120, 40);
        let text = buf_text(&buf);
        assert!(!text.contains("connecting..."));
        assert!(!text.contains("disconnected"));
        assert!(!text.contains("Quick Match"));
        assert!(!text.contains("Friend Room"));
        assert!(!text.contains("Browser"));
        assert!(!text.contains("inspector"));
        assert!(!text.contains("dossier"));
    }

    #[test]
    fn lobby_title_appears_once() {
        let model = test_model();
        let buf = render_buf(&model, 120, 40);
        let text = buf_text(&buf);
        let count = text.matches("TERMCHESS").count();
        assert_eq!(
            count, 0,
            "TERMCHESS should not appear (use termchess): {text}"
        );
        let count = text.matches("termchess").count();
        assert_eq!(count, 1, "termchess should appear exactly once: {text}");
    }

    #[test]
    fn lobby_settings_and_action_row() {
        let model = test_model();
        let buf = render_buf(&model, 120, 40);
        let text = buf_text(&buf);
        assert!(text.contains("Side"), "side row missing: {text}");
        assert!(text.contains("[ White ]"), "white side missing: {text}");
        assert!(text.contains("[ Random ]"), "random side missing: {text}");
        assert!(text.contains("[ Black ]"), "black side missing: {text}");
        assert!(text.contains("Clock"), "clock row missing: {text}");
        assert!(text.contains("[ 3+0 ]"), "3+0 clock missing: {text}");
        assert!(text.contains("[ 5+0 ]"), "5+0 clock missing: {text}");
        assert!(text.contains("[ 10+0 ]"), "10+0 clock missing: {text}");
        assert!(text.contains("[ Off ]"), "off clock missing: {text}");
        assert!(
            text.contains("[Enter] Play"),
            "start action missing: {text}"
        );
        assert!(text.contains("[?] Help"), "help missing: {text}");
        assert!(text.contains("[q] Quit"), "quit action missing: {text}");
        assert!(
            text.contains("coming soon"),
            "coming soon note missing: {text}"
        );
    }
}
