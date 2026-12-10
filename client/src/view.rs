//! Top-level view: dispatches to screen widgets. Render-only.

use crate::model::{Model, Screen};
use crate::ui::theme::{Role, UiPalette};
use crate::ui::{board, history, lobby, status};
use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::widgets::{Block, Padding, Widget};

/// Render the full frame for `model` into `buf`.
pub fn render(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette, _tick: u64) {
    // Background canvas.
    let bg = Block::default().style(theme.style(Role::Bg));
    bg.render(area, buf);

    // Full-screen manual pager: clears the board entirely so no HD board
    // bleed-through is possible on this frame.
    if model.board.show_manual {
        crate::ui::manual::render_manual(buf, area, model, theme);
        return;
    }

    // Full-screen help view: clears the board entirely on this frame.
    if model.show_help {
        crate::ui::help::render_help(buf, area, theme);
        return;
    }

    // Split the root into a main area plus a dedicated full-width 1-row footer
    // so the board panel's bottom border stays clean and the footer never
    // overlaps the board.
    let [main_area, footer_area] =
        Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(area);

    match model.screen {
        Screen::Connect => render_connect(buf, main_area, model, theme),
        Screen::Lobby => lobby::render(buf, main_area, model, theme),
        Screen::Match => render_match(buf, main_area, model, theme),
    }
    status::render(buf, footer_area, model, theme, _tick);
}

/// Sidebar width: wide enough for full clocks (`MM:SS`) and actions on any
/// terminal, narrower on compact screens.
fn sidebar_width(area_width: u16) -> u16 {
    if area_width >= 115 {
        34
    } else if area_width >= 94 {
        30
    } else {
        26
    }
}

/// The match screen: board on the left, sidebar on the right, never
// overlapping.
fn render_match(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette) {
    let sidebar_w = sidebar_width(area.width);
    let [board_pane, sidebar_pane] =
        Layout::horizontal([Constraint::Fill(1), Constraint::Length(sidebar_w)])
            .spacing(1)
            .areas(area);

    board::BoardWidget::render(buf, board_pane, model, theme);
    // Sidebar ends one line above the status footer (main_area already excludes it).
    let sidebar_area = Rect {
        x: sidebar_pane.x,
        y: sidebar_pane.y,
        width: sidebar_pane.width,
        height: area.height,
    };
    render_sidebar(buf, sidebar_area, model, theme);
}

/// The right sidebar: opponent card, a compact contextual card (game over /
/// promotion) when active, the moves card (always visible), and your card.
fn render_sidebar(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette) {
    let b = &model.board;

    // Row heights: opponent (4), middle (fills), you (4).
    let [opp_area, middle_area, you_area] = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(4),
            Constraint::Fill(1),
            Constraint::Length(4),
        ])
        .areas(area);

    render_opponent_card(buf, opp_area, model, theme);

    let contextual = b.pending_promotion.is_some() || b.game_over.is_some();
    if contextual {
        // Compact contextual card (height 6, never Fill(1)) plus the moves
        // card below it — moves stay visible even after Game Over.
        let [ctx_area, moves_area] = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(6), Constraint::Fill(1)])
            .areas(middle_area);
        if b.pending_promotion.is_some() {
            render_promotion_card(buf, ctx_area, model, theme);
        } else {
            render_game_over_card(buf, ctx_area, model, theme);
        }
        history::HistoryWidget::render(buf, moves_area, model, theme);
    } else {
        history::HistoryWidget::render(buf, middle_area, model, theme);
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
        .border_style(theme.style(Role::Border))
        .padding(Padding::horizontal(1));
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

    // Row 0: name fills the left, the MM:SS clock is right-aligned in a fixed
    // 6-col column so it never clips at any terminal width.
    if inner.height >= 1 {
        let [name_area, clock_area] =
            Layout::horizontal([Constraint::Fill(1), Constraint::Length(6)]).areas(inner);
        let name_line = Line::from(vec![Span::styled(
            format!(" {name}"),
            theme.style(Role::Fg).add_modifier(Modifier::BOLD),
        )]);
        name_line.render(
            Rect {
                x: name_area.left(),
                y: inner.top(),
                width: name_area.width,
                height: 1,
            },
            buf,
        );
        let clock_len = clock.chars().count() as u16;
        let clock_x = clock_area
            .right()
            .saturating_sub(clock_len)
            .max(clock_area.left());
        Line::from(Span::styled(&clock, theme.style(Role::Accent))).render(
            Rect {
                x: clock_x,
                y: inner.top(),
                width: clock_len,
                height: 1,
            },
            buf,
        );
    }
    // Row 2: material advantage / thinking status.
    if inner.height >= 2 {
        Line::from(Span::styled(
            format!("{advantage}{thinking}"),
            if material > 0 {
                theme.style(Role::Warn).add_modifier(Modifier::BOLD)
            } else {
                theme.style(Role::Muted)
            },
        ))
        .render(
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
        .padding(Padding::horizontal(1))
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
    } else if go.reason.contains("threefold") || go.reason.contains("50-move") {
        (
            "Draw · Draw by rules".to_string(),
            RtColor::Rgb(0x6B, 0x72, 0x80),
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

    // No horizontal padding here: the action line must fit (and never clip
    // `[q] Quit`) even on the narrowest sidebar.
    let final_move = go.final_move.as_deref().unwrap_or("—");
    let lines: Vec<Line> = vec![
        Line::from(Span::styled(
            format!(" {title}"),
            theme.style(Role::Fg).add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            format!(" Final: {final_move}"),
            theme.style(Role::Muted),
        )),
        Line::from(""),
        Line::from(Span::styled(
            " [r] Again [m] Menu [q] Quit",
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
        .border_style(border_style)
        .padding(Padding::horizontal(1));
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

    // Row 0: "you" fills the left, the MM:SS clock is right-aligned in a fixed
    // 6-col column so it never clips at any terminal width.
    if inner.height >= 1 {
        let [name_area, clock_area] =
            Layout::horizontal([Constraint::Fill(1), Constraint::Length(6)]).areas(inner);
        let name_line = Line::from(vec![Span::styled(
            " you",
            theme.style(Role::Fg).add_modifier(Modifier::BOLD),
        )]);
        name_line.render(
            Rect {
                x: name_area.left(),
                y: inner.top(),
                width: name_area.width,
                height: 1,
            },
            buf,
        );
        let clock_len = clock.chars().count() as u16;
        let clock_x = clock_area
            .right()
            .saturating_sub(clock_len)
            .max(clock_area.left());
        Line::from(Span::styled(&clock, theme.style(Role::Accent))).render(
            Rect {
                x: clock_x,
                y: inner.top(),
                width: clock_len,
                height: 1,
            },
            buf,
        );
    }
    // Row 2: turn / check / material.
    if inner.height >= 2 {
        Line::from(Span::styled(
            format!("{turn_text}{advantage}"),
            if is_turn {
                theme.style(Role::Success).add_modifier(Modifier::BOLD)
            } else if b.in_check && b.game_over.is_none() {
                theme.style(Role::Error).add_modifier(Modifier::BOLD)
            } else {
                theme.style(Role::Muted)
            },
        ))
        .render(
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
/// The panel is one row shorter than the terminal so the dedicated footer
/// row never overlaps the board's bottom border.
pub fn board_panel_rect(area: Rect, _model: &Model) -> Rect {
    let sidebar_w = sidebar_width(area.width);
    let height = area.height.saturating_sub(1);
    let [board_pane, _sidebar] =
        Layout::horizontal([Constraint::Fill(1), Constraint::Length(sidebar_w)])
            .spacing(1)
            .areas(Rect {
                x: area.left(),
                y: area.top(),
                width: area.width,
                height,
            });
    board_pane
}

use crate::chess::board::Color;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ColorChoice, Config, PieceStyle, UrlSource};
    use crate::model::{ConnStatus, GameOverModel, Model, Screen};
    use crate::ui::theme::UiPalette;
    use ratatui::backend::TestBackend;
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;

    fn checkmate_model() -> Model {
        let mut model = Model::new(Config {
            server_url: "ws://127.0.0.1:8080/ws".into(),
            username: String::new(),
            url_source: UrlSource::Default,
            ascii: false,
            color: ColorChoice::Never,
            piece_style: PieceStyle::Pixel,
            version: "0.1.0".into(),
            manual_connect: false,
            offline: true,
            reduced_motion: false,
            engine: None,
        });
        model.screen = Screen::Match;
        model.conn = ConnStatus::Offline;
        model.board.my_color = Some(Color::White);
        model.board.side_to_move = Color::White;
        model.board.opponent_name = "Easy".to_string();
        model.board.opponent_is_bot = true;
        model.board.local_bot_active = true;
        model.board.clocks_white_ms = 180_000; // 03:00
        model.board.clocks_black_ms = 179_000; // 02:59
        model.board.move_history = vec!["e4".into(), "e5".into(), "Qh4#".into()];
        model.board.game_over = Some(GameOverModel {
            result: "black_win".into(),
            reason: "checkmate".into(),
            final_move: Some("Qh4#".into()),
        });
        model
    }

    fn render(model: &Model, w: u16, h: u16) -> Buffer {
        let rect = Rect {
            x: 0,
            y: 0,
            width: w,
            height: h,
        };
        let backend = TestBackend::new(w, h);
        let mut buf = backend.buffer().clone();
        let theme = UiPalette::mono();
        super::render(&mut buf, rect, model, &theme, 0);
        buf
    }

    fn buf_text(buf: &Buffer) -> String {
        let area = buf.area();
        (0..area.height)
            .flat_map(|y| (0..area.width).map(move |x| buf[(x, y)].symbol().to_string()))
            .collect()
    }

    #[test]
    fn game_over_no_clipping_at_100x36() {
        let model = checkmate_model();
        let buf = render(&model, 100, 36);
        let text = buf_text(&buf);
        assert!(text.contains("03:00"), "full white clock missing: {text}");
        assert!(text.contains("02:59"), "full black clock missing: {text}");
        assert!(text.contains("[q] Quit"), "quit action missing: {text}");
        assert!(text.contains("moves"), "moves card missing: {text}");
        assert!(text.contains("offline"), "offline missing: {text}");
        assert!(
            !text.contains("disconnected"),
            "disconnected must not appear offline: {text}"
        );
        assert!(text.contains("[v] Art"), "footer art missing: {text}");
        assert!(text.contains("[s] Skin"), "footer skin missing: {text}");
        assert!(text.contains("[u] Undo"), "footer undo missing: {text}");
    }

    #[test]
    fn game_over_no_clipping_at_130x42() {
        let model = checkmate_model();
        let buf = render(&model, 130, 42);
        let text = buf_text(&buf);
        assert!(text.contains("03:00"));
        assert!(text.contains("02:59"));
        assert!(text.contains("[q] Quit"));
        assert!(text.contains("moves"));
        assert!(text.contains("offline"));
        assert!(!text.contains("disconnected"));
        assert!(text.contains("[v] Art"));
        assert!(text.contains("[s] Skin"));
        assert!(text.contains("[u] Undo"));
    }
}
