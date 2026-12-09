//! Tab 2: Opening Book Explorer.

use crate::chess::openings::{detect_opening, OPENINGS};
use crate::ui::theme::{Role, UiPalette};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Padding, Widget};

/// Openings explorer model.
#[derive(Debug, Clone, Default)]
pub struct OpeningsModel {
    pub selected: usize,
    pub scroll: usize,
    pub current_opening: Option<String>,
}

impl OpeningsModel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn selected_opening(&self) -> Option<&'static crate::chess::openings::Opening> {
        OPENINGS.get(self.selected.min(OPENINGS.len().saturating_sub(1)))
    }

    pub fn next(&mut self) {
        self.selected = (self.selected + 1).min(OPENINGS.len().saturating_sub(1));
    }

    pub fn prev(&mut self) {
        self.selected = self.selected.saturating_sub(1);
    }

    pub fn detect_from_history(&mut self, move_history: &[String]) {
        self.current_opening = detect_opening(move_history).map(|o| o.name.to_string());
    }
}

/// Render the openings tab.
pub fn render_openings(
    buf: &mut Buffer,
    area: Rect,
    model: &OpeningsModel,
    theme: &UiPalette,
    _tick: u64,
) {
    let inner = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.style(Role::BorderFocus))
        .title(Span::styled(
            " opening book ",
            theme
                .style(Role::Accent)
                .add_modifier(ratatui::style::Modifier::BOLD),
        ))
        .padding(Padding::horizontal(1))
        .inner(area);
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.style(Role::BorderFocus))
        .title(Span::styled(
            " opening book ",
            theme
                .style(Role::Accent)
                .add_modifier(ratatui::style::Modifier::BOLD),
        ))
        .padding(Padding::horizontal(1))
        .render(area, buf);

    let mut yy = inner.top();
    let emit = |buf: &mut Buffer, yy: &mut u16, inner: Rect, line: Line| {
        if *yy >= inner.bottom() {
            return;
        }
        let rect = Rect {
            x: inner.left(),
            y: *yy,
            width: inner.width,
            height: 1,
        };
        line.render(rect, buf);
        *yy += 1;
    };

    // Left column: opening list.
    let list_w = inner.width.saturating_sub(40);
    for (i, opening) in OPENINGS.iter().enumerate() {
        if yy >= inner.bottom() {
            break;
        }
        let selected = i == model.selected;
        let base = if selected {
            theme
                .style(Role::Accent)
                .add_modifier(ratatui::style::Modifier::BOLD)
        } else {
            theme.style(Role::Fg)
        };
        let prefix = if selected { "▸ " } else { "  " };
        let name = format!("{prefix}{}", opening.name);
        let eco = format!("  [{}]", opening.eco);
        let name_len = name.len();
        let mut line_spans: Vec<Span> = vec![Span::styled(prefix, base), Span::styled(name, base)];
        let remaining = list_w as usize - prefix.len() - name_len - eco.len();
        if remaining > 0 {
            line_spans.push(Span::styled(
                " ".repeat(remaining),
                theme.style(Role::Muted),
            ));
        }
        line_spans.push(Span::styled(eco, base));
        emit(buf, &mut yy, inner, Line::from(line_spans));
    }

    // Right panel: details for selected opening.
    if let Some(opening) = model.selected_opening() {
        let detail_x = inner.left() + list_w + 1;
        let detail_w = inner.width - list_w - 1;
        if detail_w > 0 && detail_x < inner.right() {
            let detail_rect = Rect {
                x: detail_x,
                y: inner.top(),
                width: detail_w,
                height: inner.height,
            };
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(theme.style(Role::BorderFocus))
                .title(Span::styled(" details ", theme.style(Role::Secondary)))
                .render(detail_rect, buf);
            let dinner = Block::default()
                .borders(Borders::NONE)
                .padding(Padding::horizontal(1))
                .inner(detail_rect);

            let mut dy = dinner.top();
            let det_emit = |buf: &mut Buffer, dy: &mut u16, rect: Rect, line: Line| {
                if *dy >= rect.bottom() {
                    return;
                }
                let r = Rect {
                    x: rect.left(),
                    y: *dy,
                    width: rect.width,
                    height: 1,
                };
                line.render(r, buf);
                *dy += 1;
            };

            det_emit(
                buf,
                &mut dy,
                dinner,
                Line::from(Span::styled(
                    opening.name,
                    theme
                        .style(Role::Accent)
                        .add_modifier(ratatui::style::Modifier::BOLD),
                )),
            );
            det_emit(
                buf,
                &mut dy,
                dinner,
                Line::from(Span::styled(
                    format!("ECO: {}", opening.eco),
                    theme.style(Role::Secondary),
                )),
            );
            det_emit(buf, &mut dy, dinner, Line::from(""));
            det_emit(
                buf,
                &mut dy,
                dinner,
                Line::from(vec![
                    Span::styled("Moves: ", theme.style(Role::Muted)),
                    Span::styled(opening.moves.join(" "), theme.style(Role::Fg)),
                ]),
            );
            det_emit(buf, &mut dy, dinner, Line::from(""));
            det_emit(
                buf,
                &mut dy,
                dinner,
                Line::from(vec![
                    Span::styled("Idea: ", theme.style(Role::Muted)),
                    Span::styled(opening.idea, theme.style(Role::Fg)),
                ]),
            );
            det_emit(buf, &mut dy, dinner, Line::from(""));
            det_emit(
                buf,
                &mut dy,
                dinner,
                Line::from(Span::styled(
                    "  [Enter] Practice from Position",
                    theme.style(Role::Warn),
                )),
            );

            // Current opening in live match.
            if let Some(cur) = &model.current_opening {
                det_emit(buf, &mut dy, dinner, Line::from(""));
                det_emit(
                    buf,
                    &mut dy,
                    dinner,
                    Line::from(vec![
                        Span::styled("Live: ", theme.style(Role::Warn)),
                        Span::styled(
                            cur,
                            theme
                                .style(Role::Warn)
                                .add_modifier(ratatui::style::Modifier::BOLD),
                        ),
                    ]),
                );
            }
        }
    }

    emit(
        buf,
        &mut yy,
        inner,
        Line::from(vec![
            Span::styled("  ↑/↓ ", theme.style(Role::Highlight)),
            Span::styled("browse  ", theme.style(Role::Muted)),
            Span::styled("Enter ", theme.style(Role::Highlight)),
            Span::styled("practice", theme.style(Role::Muted)),
        ]),
    );
}
