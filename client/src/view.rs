//! Top-level view: dispatches to screen widgets. Render-only.

use crate::model::{Model, Screen};
use crate::ui::theme::{Role, UiPalette};
use crate::ui::{board, history, lobby, status};
use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::widgets::{Block, Widget};

/// Render the full frame for `model` into `buf`.
pub fn render(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette, _tick: u64) {
    // Background canvas.
    let bg = Block::default().style(theme.style(Role::Bg));
    bg.render(area, buf);

    // Full-screen help view: clears the board entirely on this frame.
    if model.show_help {
        crate::ui::help::render_help(buf, area, theme);
        return;
    }

    match model.screen {
        Screen::Connect => render_connect(buf, area, model, theme),
        Screen::Lobby => lobby::render(buf, area, model, theme),
        Screen::Match => render_match(buf, area, model, theme),
    }
    // One-line status footer at the very bottom.
    let footer_y = area.bottom().saturating_sub(1);
    if footer_y >= area.top() {
        status::render(
            buf,
            Rect {
                x: area.left(),
                y: footer_y,
                width: area.width,
                height: 1,
            },
            model,
            theme,
            0,
        );
    }
}

/// The match screen: board on the left, sidebar on the right, never
// overlapping.
fn render_match(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette) {
    let sidebar_w = if area.width >= 100 { 32 } else { 28 };
    let [board_pane, sidebar_pane] =
        Layout::horizontal([Constraint::Fill(1), Constraint::Length(sidebar_w)])
            .spacing(1)
            .areas(area);

    board::BoardWidget::render(buf, board_pane, model, theme);
    // Sidebar ends one line above the status footer.
    let sidebar_h = area.height.saturating_sub(1);
    let sidebar_area = Rect {
        x: sidebar_pane.x,
        y: sidebar_pane.y,
        width: sidebar_pane.width,
        height: sidebar_h,
    };
    render_sidebar(buf, sidebar_area, model, theme);
}

/// The right sidebar: opponent card, moves card (or inline contextual card),
/// and your card.
fn render_sidebar(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette) {
    let b = &model.board;

    // Row heights: opponent (4), content (min), you (4).
    let [opp_area, content_area, you_area] = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(4),
            Constraint::Min(0),
            Constraint::Length(4),
        ])
        .areas(area);

    render_opponent_card(buf, opp_area, model, theme);

    // Inline contextual card takes over the content area when active.
    if b.pending_promotion.is_some() {
        render_promotion_card(buf, content_area, model, theme);
    } else if b.game_over.is_some() {
        render_game_over_card(buf, content_area, model, theme);
    } else {
        history::HistoryWidget::render(buf, content_area, model, theme);
    }

    render_you_card(buf, you_area, model, theme);
}

fn render_opponent_card(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette) {
    use ratatui::style::Modifier;
    use ratatui::text::{Line, Span};
    use ratatui::widgets::{Block, BorderType, Borders};

    let b = &model.board;
    let my_color = b.my_color.unwrap_or(Color::White);
    let opp_color = match my_color {
        Color::White => Color::Black,
        Color::Black => Color::White,
    };
    let clock_ms = match opp_color {
        Color::White => b.clocks_white_ms,
        Color::Black => b.clocks_black_ms,
    };
    let clock = crate::view::status::format_clock(clock_ms);
    let name = if b.opponent_name.is_empty() {
        "opponent".to_string()
    } else {
        b.opponent_name.clone()
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.style(Role::Border));
    let inner = block.inner(area);
    block.render(area, buf);

    let material = b.material_lead(opp_color);
    let advantage = match material.cmp(&0) {
        std::cmp::Ordering::Greater => format!(" +{}", material / 100),
        std::cmp::Ordering::Less => format!(" {}", material / 100),
        std::cmp::Ordering::Equal => String::new(),
    };

    let thinking = if b.local_bot_active && b.bot_thinking && b.game_over.is_none() {
        " thinking..."
    } else {
        ""
    };

    let row1 = Line::from(vec![
        Span::styled(
            format!(" {name}"),
            theme.style(Role::Fg).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            " ".repeat(
                (inner.width as usize)
                    .saturating_sub(2)
                    .saturating_sub(name.len() + 4),
            ),
            theme.style(Role::Muted),
        ),
        Span::styled(format!(" {clock}"), theme.style(Role::Accent)),
    ]);
    let row2 = Line::from(vec![Span::styled(
        format!("{advantage}{thinking}"),
        if material > 0 {
            theme.style(Role::Warn).add_modifier(Modifier::BOLD)
        } else {
            theme.style(Role::Muted)
        },
    )]);
    if inner.height >= 2 {
        row1.render(
            Rect {
                x: inner.left(),
                y: inner.top(),
                width: inner.width,
                height: 1,
            },
            buf,
        );
        row2.render(
            Rect {
                x: inner.left(),
                y: inner.top() + 1,
                width: inner.width,
                height: 1,
            },
            buf,
        );
    }
}

fn render_promotion_card(buf: &mut Buffer, area: Rect, _model: &Model, theme: &UiPalette) {
    use ratatui::text::{Line, Span};
    use ratatui::widgets::{Block, BorderType, Borders};

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.style(Role::Accent))
        .title(Span::styled(
            " Promote ",
            theme
                .style(Role::Accent)
                .add_modifier(ratatui::style::Modifier::BOLD),
        ));
    let inner = block.inner(area);
    block.render(area, buf);

    let hint = Line::from(vec![Span::styled(
        "  [Q] Queen  [R] Rook  [B] Bishop  [N] Knight ",
        theme.style(Role::Fg),
    )]);
    if inner.height >= 1 {
        hint.render(
            Rect {
                x: inner.left(),
                y: inner.top(),
                width: inner.width,
                height: 1,
            },
            buf,
        );
    }
}

fn render_game_over_card(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette) {
    use ratatui::style::{Color as RtColor, Modifier};
    use ratatui::text::{Line, Span};
    use ratatui::widgets::{Block, BorderType, Borders};

    let go = model.board.game_over.as_ref().unwrap();
    let white_won = go.result == "white_win" || go.reason.contains("White wins");
    let is_timeout = go.reason.contains("timed out");

    let (title, border_color) = if is_timeout {
        let winner = if white_won { "White" } else { "Black" };
        (
            format!("Time out · {winner} wins on time"),
            RtColor::Rgb(0xF5, 0x9E, 0x0B),
        )
    } else if go.reason.contains("checkmate") {
        let winner = if white_won { "White" } else { "Black" };
        (
            format!("Checkmate · {winner} wins"),
            RtColor::Rgb(0xEF, 0x44, 0x44),
        )
    } else if go.reason.contains("stalemate") {
        (
            "Stalemate · Draw".to_string(),
            RtColor::Rgb(0xF5, 0x9E, 0x0B),
        )
    } else {
        (
            "Draw · Insufficient material".to_string(),
            RtColor::Rgb(0x6B, 0x72, 0x80),
        )
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.style(Role::Error).fg(border_color))
        .title(Span::styled(
            " Game Over ",
            theme
                .style(Role::Error)
                .fg(border_color)
                .add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(area);
    block.render(area, buf);

    let final_move = go.final_move.as_deref().unwrap_or("—");
    let lines: Vec<Line> = vec![
        Line::from(Span::styled(
            format!(" {title}"),
            theme.style(Role::Fg).add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            format!(" Final move: {final_move}"),
            theme.style(Role::Muted),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "  [r] Rematch  [m] Menu  [q] Quit",
            theme.style(Role::Fg),
        )),
    ];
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
}

fn render_you_card(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette) {
    use ratatui::style::Modifier;
    use ratatui::text::{Line, Span};
    use ratatui::widgets::{Block, BorderType, Borders};

    let b = &model.board;
    let my_color = b.my_color.unwrap_or(Color::White);
    let clock_ms = match my_color {
        Color::White => b.clocks_white_ms,
        Color::Black => b.clocks_black_ms,
    };
    let clock = crate::view::status::format_clock(clock_ms);
    let is_turn = b.my_turn() && b.game_over.is_none();
    let border_style = if is_turn {
        theme.style(Role::Success)
    } else {
        theme.style(Role::Border)
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(border_style);
    let inner = block.inner(area);
    block.render(area, buf);

    let material = b.material_lead(my_color);
    let advantage = match material.cmp(&0) {
        std::cmp::Ordering::Greater => format!(" +{}", material / 100),
        std::cmp::Ordering::Less => format!(" {}", material / 100),
        std::cmp::Ordering::Equal => String::new(),
    };

    let turn_text = if is_turn {
        " ● your turn"
    } else if b.in_check && b.game_over.is_none() {
        "  CHECK"
    } else {
        ""
    };

    let row1 = Line::from(vec![
        Span::styled(" you", theme.style(Role::Fg).add_modifier(Modifier::BOLD)),
        Span::styled(
            " ".repeat(inner.width.saturating_sub(2).saturating_sub(5) as usize),
            theme.style(Role::Muted),
        ),
        Span::styled(format!(" {clock}"), theme.style(Role::Accent)),
    ]);
    let row2 = Line::from(vec![Span::styled(
        format!("{turn_text}{advantage}"),
        if is_turn {
            theme.style(Role::Success).add_modifier(Modifier::BOLD)
        } else if b.in_check && b.game_over.is_none() {
            theme.style(Role::Error).add_modifier(Modifier::BOLD)
        } else {
            theme.style(Role::Muted)
        },
    )]);
    if inner.height >= 2 {
        row1.render(
            Rect {
                x: inner.left(),
                y: inner.top(),
                width: inner.width,
                height: 1,
            },
            buf,
        );
        row2.render(
            Rect {
                x: inner.left(),
                y: inner.top() + 1,
                width: inner.width,
                height: 1,
            },
            buf,
        );
    }
}

fn render_connect(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette) {
    use ratatui::text::{Line, Span};
    use ratatui::widgets::{Paragraph, Widget};

    let inner = crate::ui::widgets::frame(buf, area, Some("connect"), theme.style(Role::Accent));
    let lines = vec![
        Line::from(""),
        Line::from(Span::styled(
            format!("server: {}", model.config.server_url),
            theme.style(Role::Fg),
        )),
        Line::from(Span::styled(
            format!("source: {}", model.config.url_source),
            theme.style(Role::Muted),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "press Enter to connect",
            theme.style(Role::Highlight),
        )),
        Line::from(Span::styled("q to quit", theme.style(Role::Muted))),
    ];
    let text: ratatui::text::Text = lines.into_iter().collect();
    Paragraph::new(text).render(inner, buf);
}

/// The rect of the left board panel (outer, including its rounded frame).
pub fn board_panel_rect(area: Rect, _model: &Model) -> Rect {
    let sidebar_w = if area.width >= 100 { 32 } else { 28 };
    let [board_pane, _sidebar] =
        Layout::horizontal([Constraint::Fill(1), Constraint::Length(sidebar_w)])
            .spacing(1)
            .areas(area);
    board_pane
}

use crate::chess::board::Color;
