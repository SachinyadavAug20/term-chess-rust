//! Top-level view: dispatches to screen widgets. Render-only.

use crate::model::{Model, Screen};
use crate::ui::theme::{Role, Theme};
use crate::ui::widgets::{apply_theme, frame};
use crate::ui::{board, chat, help, history, lobby, status};
use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph, Widget};

/// Render the full frame for `model` into `buf`.
pub fn render(buf: &mut Buffer, area: Rect, model: &Model, tick: u64) {
    let theme = apply_theme(model.config.color, model.config.ascii);

    // Background.
    let bg = ratatui::widgets::Block::default().style(theme.style(Role::Bg));
    bg.render(area, buf);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(4)])
        .split(area);

    match model.screen {
        Screen::Connect => render_connect(buf, chunks[0], model, &theme),
        Screen::Lobby => lobby::render(buf, chunks[0], model, &theme, tick),
        Screen::Match => {
            let bchunks = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(60), Constraint::Percentage(40)])
                .split(chunks[0]);
            board::BoardWidget::render(buf, bchunks[0], model, &theme);
            let right_chunks = if model.config.offline {
                // Hide chat in offline mode; give vertical space to history.
                Layout::default()
                    .direction(Direction::Vertical)
                    .constraints([Constraint::Length(5), Constraint::Min(0)])
                    .split(bchunks[1])
            } else {
                Layout::default()
                    .direction(Direction::Vertical)
                    .constraints([
                        Constraint::Length(5),
                        Constraint::Min(0),
                        Constraint::Length(8),
                    ])
                    .split(bchunks[1])
            };
            render_match_header(buf, right_chunks[0], model, &theme);
            history::HistoryWidget::render(buf, right_chunks[1], model, &theme);
            if !model.config.offline {
                chat::ChatWidget::render(
                    buf,
                    right_chunks[2],
                    model,
                    &theme,
                    matches!(model.board.focus, crate::model::FocusMode::Chat),
                );
            }
            if model.board.command.open {
                render_command_palette(buf, bchunks[0], model, &theme);
            }
        }
    }

    status::render(buf, chunks[1], model, &theme, tick);

    // Overlays (rendered full-screen over everything).
    if model.show_help {
        help::HelpOverlay::render(buf, area, &theme);
    }
    if model.board.resign_confirm.shown {
        render_resign_confirm(buf, area, &theme);
    }
    if model.board.game_over.shown {
        render_game_over(buf, area, model, &theme);
    }
    if model.error.is_some() {
        render_error(buf, area, model, &theme);
    }
}

fn render_match_header(buf: &mut Buffer, area: Rect, model: &Model, theme: &Theme) {
    use crate::chess::board::{Color, PieceKind};
    use crate::ui::theme::PIECE_MATERIAL;
    let b = &model.board;
    let opp = if b.opponent_is_bot {
        if model.config.offline {
            format!(" [OFFLINE BOT · {}]", b.opponent_name)
        } else {
            format!(" [BOT · {}]", b.opponent_name)
        }
    } else {
        format!(" {}", b.opponent_name)
    };
    let w_min = b.clocks_white_ms / 60_000;
    let w_sec = (b.clocks_white_ms % 60_000) / 1000;
    let b_min = b.clocks_black_ms / 60_000;
    let b_sec = (b.clocks_black_ms % 60_000) / 1000;
    let me = model
        .user
        .as_ref()
        .map(|u| u.username.as_str())
        .unwrap_or("you");
    let my_color = b.my_color.unwrap_or(Color::White);
    // Opponent clock = the clock of the player who is NOT me.
    let (opp_min, opp_sec) = if my_color == Color::White {
        (b_min, b_sec)
    } else {
        (w_min, w_sec)
    };
    // My clock = my own clock.
    let (my_min, my_sec) = if my_color == Color::White {
        (w_min, w_sec)
    } else {
        (b_min, b_sec)
    };
    let turn = if model.config.offline && b.local_bot_active {
        if b.side_to_move == b.my_color.unwrap_or(Color::White) {
            "  your turn"
        } else {
            "  bot thinking"
        }
    } else {
        ""
    };
    // Material score from "my" perspective (captured_black = opp pieces I captured).
    let my_material: u32 = b
        .captured_black
        .iter()
        .map(|k| PIECE_MATERIAL[*k as usize])
        .sum();
    let opp_material: u32 = b
        .captured_white
        .iter()
        .map(|k| PIECE_MATERIAL[*k as usize])
        .sum();
    let material_delta = my_material as i32 - opp_material as i32;
    let material_text = match material_delta.cmp(&0) {
        std::cmp::Ordering::Greater => format!(" +{material_delta}"),
        std::cmp::Ordering::Less => format!(" {material_delta}"),
        std::cmp::Ordering::Equal => "".to_string(),
    };
    // Captured piece symbols: my captures shown as black pieces, opp captures as white pieces.
    let captured_letters: String = b
        .captured_black
        .iter()
        .map(|k| match k {
            PieceKind::Pawn => "♟",
            PieceKind::Knight => "♞",
            PieceKind::Bishop => "♝",
            PieceKind::Rook => "♜",
            PieceKind::Queen => "♛",
            PieceKind::King => "♚",
        })
        .collect();
    let opp_captured_letters: String = b
        .captured_white
        .iter()
        .map(|k| match k {
            PieceKind::Pawn => "♙",
            PieceKind::Knight => "♘",
            PieceKind::Bishop => "♗",
            PieceKind::Rook => "♖",
            PieceKind::Queen => "♕",
            PieceKind::King => "♔",
        })
        .collect();
    let lines = vec![
        Line::from(vec![
            Span::styled(opp, theme.style(Role::Fg)),
            Span::styled(
                format!("   {opp_min}:{opp_sec:02}"),
                theme.style(Role::Accent),
            ),
        ]),
        Line::from(vec![
            Span::styled(format!(" {me}  {turn}"), theme.style(Role::Fg)),
            Span::styled(
                format!("   {my_min}:{my_sec:02}"),
                theme.style(Role::Accent),
            ),
        ]),
        Line::from(vec![
            Span::styled("  Captured: ", theme.style(Role::Muted)),
            Span::styled(
                format!("{captured_letters}{material_text} "),
                theme.style(Role::Accent),
            ),
            Span::styled(opp_captured_letters, theme.style(Role::Muted)),
        ]),
    ];
    let text: ratatui::text::Text = lines.into_iter().collect();
    Paragraph::new(text).render(area, buf);
}

fn render_connect(buf: &mut Buffer, area: Rect, model: &Model, theme: &Theme) {
    let inner = frame(buf, area, Some("connect"), theme.style(Role::Accent));
    let url = &model.config.server_url;
    let lines = vec![
        Line::from(""),
        Line::from(Span::styled(
            format!("server: {url}"),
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
    Paragraph::new(lines).render(inner, buf);
}

fn render_error(buf: &mut Buffer, area: Rect, model: &Model, theme: &Theme) {
    let text = model.error.as_deref().unwrap_or("");
    let width = area.width.max(20) as usize;
    let inner_w = width.saturating_sub(4);
    let x = area.left() + 2;
    let y = area.top() + area.height / 2;
    let lines: Vec<Line> = vec![
        Line::from(Span::styled("error", theme.style(Role::Error))),
        Line::from(Span::styled(text, theme.style(Role::Fg))),
    ];
    // Clear the area first so nothing bleeds through.
    Clear.render(
        Rect {
            x: x.saturating_sub(1),
            y: y.saturating_sub(1),
            width: inner_w as u16 + 2,
            height: 6,
        },
        buf,
    );
    let paragraph = Paragraph::new(lines).block(
        ratatui::widgets::Block::default()
            .borders(ratatui::widgets::Borders::ALL)
            .border_style(theme.style(Role::Error)),
    );
    let rect = Rect {
        x,
        y,
        width: inner_w as u16,
        height: 4,
    };
    paragraph.render(rect, buf);
}

fn render_command_palette(buf: &mut Buffer, area: Rect, model: &Model, theme: &Theme) {
    let input = &model.board.command.input;
    let commands = [
        "resign",
        "quit",
        "draw",
        "flip",
        "ascii",
        "help",
        "reconnect",
        "debug",
    ];
    let filtered: Vec<&str> = commands
        .iter()
        .copied()
        .filter(|c| c.starts_with(&input.to_lowercase()))
        .collect();

    let mut lines: Vec<Line> = vec![];
    lines.push(Line::from(Span::styled(
        format!(":{}", input),
        theme.style(Role::Fg),
    )));
    if input.is_empty() {
        for c in commands {
            lines.push(Line::from(Span::styled(
                format!("  {c}"),
                theme.style(Role::Muted),
            )));
        }
    } else if filtered.is_empty() {
        lines.push(Line::from(Span::styled(
            format!("unknown command: {input}"),
            theme.style(Role::Error),
        )));
    } else {
        for c in filtered.iter().take(6) {
            lines.push(Line::from(Span::styled(
                format!("  {c}"),
                theme.style(Role::Fg),
            )));
        }
        if filtered.len() > 6 {
            lines.push(Line::from(Span::styled(
                format!("  ... {} more", filtered.len() - 6),
                theme.style(Role::Muted),
            )));
        }
    }

    let h = (lines.len() + 2).clamp(2, 9) as u16;
    let y = area.top() + area.height.saturating_sub(h + 2);
    let rect = Rect {
        x: area.left(),
        y,
        width: area.width,
        height: h,
    };
    let inner = frame(buf, rect, Some("commands"), theme.style(Role::Accent));
    let height = inner.height as usize;
    let limit = height;
    for (i, line) in lines.iter().enumerate() {
        if i >= limit {
            break;
        }
        let rect = Rect {
            x: inner.left(),
            y: inner.top() + i as u16,
            width: inner.width,
            height: 1,
        };
        line.clone().render(rect, buf);
    }
}

fn render_resign_confirm(buf: &mut Buffer, area: Rect, theme: &Theme) {
    let w = u16::min(32, area.width.saturating_sub(2));
    let x = area.left() + (area.width.saturating_sub(w)) / 2;
    let y = area.top() + area.height / 3;
    let rect = Rect {
        x,
        y,
        width: w,
        height: 6,
    };
    // Clear first so nothing bleeds through.
    Clear.render(rect, buf);
    let inner = frame(buf, rect, Some("resign"), theme.style(Role::Warn));
    let lines: Vec<Line> = vec![
        Line::from(""),
        Line::from(Span::styled("resign the game?", theme.style(Role::Fg))),
        Line::from(""),
        Line::from(Span::styled(
            "  y = resign   n = cancel",
            theme.style(Role::Muted),
        )),
    ];
    let _: ratatui::text::Text = lines.iter().cloned().collect();
    let height = inner.height as usize;
    let limit = height;
    for (i, line) in lines.iter().enumerate() {
        if i >= limit {
            break;
        }
        let rect = Rect {
            x: inner.left(),
            y: inner.top() + i as u16,
            width: inner.width,
            height: 1,
        };
        line.clone().render(rect, buf);
    }
}

fn render_game_over(buf: &mut Buffer, area: Rect, model: &Model, theme: &Theme) {
    let go = &model.board.game_over;
    let w = u16::min(46, area.width.saturating_sub(2));
    let x = area.left() + (area.width.saturating_sub(w)) / 2;
    let y = area.top() + area.height / 4;
    let rect = Rect {
        x,
        y,
        width: w,
        height: 9,
    };
    // Clear first so nothing bleeds through.
    Clear.render(rect, buf);
    let inner = frame(buf, rect, Some("game over"), theme.style(Role::Error));
    let my_delta = go.rating_delta;
    let delta_text = if model.config.offline {
        "".to_string()
    } else {
        match my_delta {
            d if d > 0 => format!("rating +{d}"),
            d if d < 0 => format!("rating {d}"),
            _ => "rating 0".to_string(),
        }
    };
    let final_move = go.final_move.as_deref().unwrap_or("—").to_string();
    let mut lines: Vec<Line> = vec![];
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        format!("  {}", go.reason),
        theme.style(Role::Fg),
    )));
    lines.push(Line::from(Span::styled(
        format!("  result: {}", go.result),
        theme.style(Role::Muted),
    )));
    lines.push(Line::from(Span::styled(
        format!("  final move: {final_move}"),
        theme.style(Role::Muted),
    )));
    if !delta_text.is_empty() {
        lines.push(Line::from(Span::styled(
            format!("  {delta_text}"),
            theme.style(Role::Accent),
        )));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "  [r] rematch   [l] lobby   [q] quit",
        theme.style(Role::Fg),
    )));
    let text: ratatui::text::Text = lines.iter().cloned().collect();
    let _ = text;
    let height = inner.height as usize;
    let limit = height;
    for (i, line) in lines.iter().enumerate() {
        if i >= limit {
            break;
        }
        let rect = Rect {
            x: inner.left(),
            y: inner.top() + i as u16,
            width: inner.width,
            height: 1,
        };
        line.clone().render(rect, buf);
    }
}
