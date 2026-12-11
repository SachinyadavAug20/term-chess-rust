//! Quick-start manual pager (`?` / `m`). Plain-English, scannable cheat sheet.
//! Render-only: never mutates `Model`.

use crate::model::Model;
use crate::ui::theme::{Role, UiPalette};
use ratatui::buffer::Buffer;
use ratatui::layout::{Alignment, Constraint, Direction, Flex, Layout, Position, Rect};
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::block::Title;
use ratatui::widgets::{Block, BorderType, Borders, Padding, Widget};

/// One quick-start section: a heading plus keycap rows.
struct Section {
    heading: &'static str,
    rows: &'static [(&'static str, &'static str)],
}

/// Simple, plain-English quick-start content.
fn manual_sections() -> Vec<Section> {
    vec![
        Section {
            heading: "MOVING PIECES",
            rows: &[
                ("Click", "Click a piece, then click a highlighted square"),
                ("Arrows + Enter", "Move the cursor and pick a square"),
                ("Space  or  ;", "Quick Jump — tap a piece's letter, then a target letter (e.g. Space → f → d plays e4 in 2 taps)"),
                ("Type move", "Type chess moves directly: e4, Nf3, exd5, O-O, e8=Q"),
            ],
        },
        Section {
            heading: "HELPFUL TOOLS",
            rows: &[
                ("x", "X-Ray view — highlights square control and undefended pieces"),
                ("u", "Undo your last turn + shows a 1-line Coach tip"),
                ("Premove", "Enter your next move while the bot thinks to play instantly"),
            ],
        },
        Section {
            heading: "BOARD & MATCH",
            rows: &[
                ("v", "Switch piece art (hd, pixel, unicode)"),
                ("s", "Switch board theme"),
                ("f", "Flip board view"),
                ("Ctrl+R", "Resign current game"),
                ("r  /  m", "Rematch or return to Menu after a game"),
            ],
        },
        Section {
            heading: "TIPS",
            rows: &[
                ("", "Start on Easy if you want a relaxed match; Master plays full strength."),
                ("", "Your board art, skin, and clock preferences save automatically."),
                ("", "If an enemy pawn captures sideways, that's en passant — not a bug."),
            ],
        },
    ]
}

/// Compute the total number of lines across all sections, used to clamp scroll.
fn total_lines(sections: &[Section]) -> u16 {
    let mut n: u16 = 0;
    for s in sections {
        n += 1; // heading
        n += s.rows.len() as u16; // one line per row
        n += 1; // blank separator
    }
    n
}

/// Render the manual pager, centered with generous padding.
pub fn render_manual(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette) {
    // Clear the entire frame first - no board bleed-through on this frame.
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            if let Some(cell) = buf.cell_mut(Position::new(x, y)) {
                cell.reset();
                cell.set_bg(theme.bg_canvas);
            }
        }
    }

    let sections = manual_sections();
    let total = total_lines(&sections);

    // Clamp scroll offset to content.
    let scroll = model.board.manual_scroll.min(total.saturating_sub(1));

    let card_w = u16::min(area.width.saturating_sub(6), 68);
    let card_h = u16::min(area.height.saturating_sub(4), 28);
    let card = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(card_h)])
        .flex(Flex::Center)
        .split(area)[0];
    let card = Rect {
        x: area.left() + (area.width.saturating_sub(card_w)) / 2,
        ..card
    };

    let heading_style = theme.style(Role::Accent).add_modifier(Modifier::BOLD);
    let key_style = theme.style(Role::Accent).add_modifier(Modifier::BOLD);
    let desc_style = theme.style(Role::Fg);
    let muted_style = theme.style(Role::Muted);

    #[allow(deprecated)]
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.style(Role::BorderFocus))
        .title(
            Title::from(Line::from(Span::styled(" how to play ", heading_style)))
                .position(ratatui::widgets::block::Position::Top)
                .alignment(Alignment::Left),
        )
        .title(
            Title::from(Line::from(Span::styled(" termchess ", muted_style)))
                .position(ratatui::widgets::block::Position::Top)
                .alignment(Alignment::Right),
        )
        .padding(Padding::new(3, 3, 1, 1));
    let inner = block.inner(card);
    block.render(card, buf);

    // Flatten sections into renderable lines.
    let mut all_lines: Vec<Line> = Vec::new();
    for s in &sections {
        all_lines.push(Line::from(Span::styled(s.heading, heading_style)));
        for (key, desc) in s.rows {
            if key.is_empty() {
                // Description-only tip line.
                all_lines.push(Line::from(Span::styled(format!("  {desc}"), desc_style)));
            } else {
                let key_pad = format!("{key:<14}");
                all_lines.push(Line::from(vec![
                    Span::styled(key_pad, key_style),
                    Span::styled(*desc, desc_style),
                ]));
            }
        }
        all_lines.push(Line::from(""));
    }

    let inner_h = inner.height as usize;
    let start = scroll as usize;
    let end = (start + inner_h).min(all_lines.len());
    let visible = &all_lines[start..end];

    let mut yy = inner.top();
    for line in visible {
        if yy >= inner.bottom() {
            break;
        }
        let render_area = Rect {
            x: inner.left(),
            y: yy,
            width: inner.width,
            height: 1,
        };
        line.render(render_area, buf);
        yy += 1;
    }

    // Footer bar: left hints + right scroll pct.
    let footer_y = card.bottom().saturating_sub(1);
    let left_text = " j/k scroll   q/Esc back ";
    let left = Line::from(Span::styled(left_text, muted_style));
    let left_w = left_text.chars().count() as u16;
    left.render(
        Rect {
            x: inner.left(),
            y: footer_y,
            width: left_w,
            height: 1,
        },
        buf,
    );
    let pct = if total > 0 {
        (scroll as u32 * 100 / total as u32) as u16
    } else {
        0
    };
    let right_text = format!(" {pct}% ");
    let right_w = right_text.chars().count() as u16;
    let right = Line::from(Span::styled(right_text, muted_style));
    let right_x = inner.right().saturating_sub(right_w).max(inner.left());
    right.render(
        Rect {
            x: right_x,
            y: footer_y,
            width: right_w,
            height: 1,
        },
        buf,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_has_required_sections() {
        let sections = manual_sections();
        let names: Vec<&str> = sections.iter().map(|s| s.heading).collect();
        for required in ["MOVING PIECES", "HELPFUL TOOLS", "BOARD & MATCH", "TIPS"] {
            assert!(
                names.contains(&required),
                "missing manual section: {required}"
            );
        }
    }

    #[test]
    fn manual_no_jargon() {
        let sections = manual_sections();
        let all: String = sections
            .iter()
            .flat_map(|s| {
                std::iter::once(s.heading.to_string())
                    .chain(s.rows.iter().map(|(k, d)| format!("{k}{d}")))
            })
            .collect();
        assert!(
            !all.contains("external crates"),
            "manual should not mention external crates: {all}"
        );
        assert!(
            !all.contains("event loop"),
            "manual should not mention event loop: {all}"
        );
    }

    #[test]
    fn total_lines_is_positive() {
        let sections = manual_sections();
        assert!(total_lines(&sections) > 0);
    }

    #[test]
    fn scroll_clamped_to_content() {
        let sections = manual_sections();
        let total = total_lines(&sections);
        let scroll = total.saturating_sub(1);
        assert!(scroll < total, "scroll {scroll} not clamped to {total}");
    }
}
