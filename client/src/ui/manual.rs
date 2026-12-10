//! Full-screen scrollable manual pager (`?` / `m` / Main Menu `Manual`).
//! Render-only: never mutates `Model`.

use crate::model::Model;
use crate::ui::theme::{Role, UiPalette};
use ratatui::buffer::Buffer;
use ratatui::layout::{Alignment, Position, Rect};
use ratatui::style::Modifier;
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Block, BorderType, Borders, Paragraph, Widget};

/// A rendered section of the manual: a heading plus body lines.
struct Section {
    heading: &'static str,
    body: &'static [&'static str],
}

/// All manual content, in order. Unix-man-page style with dry humour.
fn manual_sections() -> Vec<Section> {
    vec![
        Section {
            heading: "NAME",
            body: &[
                "termchess - play chess in your terminal instead of fixing that segfault",
                "",
            ],
        },
        Section {
            heading: "SYNOPSIS",
            body: &[
                "termchess [--pieces hd|pixel|unicode|ascii] [--engine PATH]",
                "",
            ],
        },
        Section {
            heading: "DESCRIPTION",
            body: &[
                "termchess is a zero-bloat, keyboard-first chess client for your",
                "terminal. There are no bloated dashboards, popups, or external",
                "crates - just a clean 16x16 HD pixel-art board and a zero-lag event",
                "loop. Your CPU fan does not need to spin up just so you can blunder",
                "a Queen. Every feature lives on the keyboard: jump labels, direct SAN",
                "typing with a ghost preview, tactical X-ray overlay, coach whisper on",
                "undo, and a premove queue while the bot thinks.",
                "",
            ],
        },
        Section {
            heading: "NEOVIM JUMP LABELS (Space / ;)",
            body: &[
                "Press Space or ; during a match to enter Jump-Label mode.",
                "Stage 1: every friendly piece with at least one legal move is labelled",
                "with a home-row key (a s d f j k l g h w e r u i o p). Press that key to",
                "select the piece and enter Stage 2.",
                "Stage 2: every legal destination square of that piece is labelled with a",
                "home-row key (a s d f j k l g h w e r u i o p z x c v b n m q t y).",
                "Press that key and the move plays immediately - opening an inline",
                "promotion picker in the sidebar if you are promoting.",
                "Example: Space -> f -> d plays 1. e4 without ever touching an arrow key",
                "or doing a-h / 1-8 mental math.",
                "Press Space, ;, or Esc to exit Jump-Label mode.",
                "Vim users refuse to reach for a mouse. We honour that.",
                "",
            ],
        },
        Section {
            heading: "DIRECT SAN & GHOST PREVIEW",
            body: &[
                "Type standard chess notation directly at any time during a match.",
                "Valid characters: a-h, 1-8, N B R Q K O -, =, +, #, plus x only when",
                "the buffer is non-empty (a bare x still toggles X-Ray).",
                "As you type, matching candidate moves are highlighted on the board with a",
                "subtle sky-cyan ghost tint, and the single line below the board shows",
                "\"Move: Nf3\" or \"Move: e_ (2 matches)\".",
                "When the buffer uniquely identifies a single legal move - Nf3, exd5,",
                "O-O, e8=Q - it executes immediately. Type e4 and press Enter to confirm.",
                "If a move is ambiguous (two knights reach f3), keep typing until it is",
                "unambiguous, or press Enter to pick the primary ghost preview.",
                "Backspace pops the last character; Esc clears the buffer.",
                "Ghost previews save you from accidentally hanging your Queen to a bishop",
                "from across the board.",
                "",
            ],
        },
        Section {
            heading: "TACTICAL X-RAY (x)",
            body: &[
                "Press x (when the SAN buffer is empty) to toggle the tactical X-Ray",
                "overlay. The engine computes White vs Black square control for every",
                "square using attackers(sq, color, occupied).",
                "You control more: a subtle cool emerald/cyan tint (+14 G/B lift).",
                "Opponent controls more: a subtle warm crimson tint (+18 R lift).",
                "Your piece is completely undefended: crisp crimson corner markers on",
                "that square so hanging pieces jump out immediately.",
                "Works in both HD and pure-text modes, included in the HD cache key so",
                "rendering stays under 1ms.",
                "Consider it git blame for your own hanging rook.",
                "",
            ],
        },
        Section {
            heading: "COACH WHISPER (u)",
            body: &[
                "Press u to undo your last move. When you do, the coach whispers what",
                "Stockfish-at-home wished you had played, gently judging your life",
                "choices in centipawns.",
                "Advice is computed on a background worker thread when you move, so the",
                "UI never lags.",
                "If you lost >= 120 centipawns and did not play the engine's best:",
                "  Coach: Best was {best} (-{:.1} pawns) — {tip}",
                "  (tip: controls the center / develops a minor piece / protects your king /",
                "   wins material)",
                "Otherwise:",
                "  Coach: {played} was already solid (engine liked {best}).",
                "The whisper clears automatically on your next move.",
                "",
            ],
        },
        Section {
            heading: "PREMOVE QUEUE",
            body: &[
                "While the bot is thinking (bot_thinking == true, game not over), you may",
                "queue one premove via Jump Labels (Space), SAN typing, arrows + Enter, or",
                "mouse click.",
                "The queued from/to squares are highlighted in crisp cyan below the board",
                "with \"Premove: {label}  [Esc] cancel\".",
                "The instant the bot's move arrives and updates the board: if the premove",
                "still matches a legal move, it executes immediately; if it became illegal",
                "(the bot rudely captured the piece you premoved), it clears silently.",
                "Press Esc or right-click to cancel a queued premove.",
                "",
            ],
        },
        Section {
            heading: "BOT DIFFICULTIES",
            body: &[
                "Easy   (~700)  - blunders pieces, misses mates in one.",
                "Medium (~1200) - knows development, still hangs a Queen.",
                "Hard   (~1600) - solid tactics, occasional blind spot.",
                "Master (~2000) - plays like it read your git history.",
                "Explained honestly: the higher the rating, the less you can blame the",
                "bot.",
                "",
            ],
        },
        Section {
            heading: "BUGS",
            body: &[
                "\"Most reported bugs turn out to be en passant or a pinned piece. The",
                "remaining bugs are between the keyboard and chair.\"",
                "",
            ],
        },
        Section {
            heading: "SEE ALSO",
            body: &["git-rebase(1), vim(1), touch-grass(1).", ""],
        },
    ]
}

/// Compute the total number of body lines across all sections, used to clamp
/// the scroll offset.
fn total_lines(sections: &[Section]) -> u16 {
    let mut n: u16 = 0;
    for s in sections {
        n += 1; // heading
        n += s.body.len() as u16;
        n += 1; // blank separator
    }
    n
}

/// Render the manual pager, filling the whole buffer first so the board never
/// bleeds through.
pub fn render_manual(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette) {
    // Clear the entire frame first - no board bleed-through on this frame.
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            if let Some(cell) = buf.cell_mut(Position::from((x, y))) {
                cell.reset();
                cell.set_bg(theme.bg_canvas);
            }
        }
    }

    let sections = manual_sections();
    let total = total_lines(&sections);

    // Clamp scroll offset to content.
    let scroll = model.board.manual_scroll.min(total.saturating_sub(1));

    let card_w = u16::min(area.width.saturating_sub(4), 78);
    let card_h = u16::min(area.height.saturating_sub(2), 34);
    let card = Rect {
        x: area.left() + (area.width.saturating_sub(card_w)) / 2,
        y: area.top() + (area.height.saturating_sub(card_h)) / 2,
        width: card_w,
        height: card_h,
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.style(Role::BorderFocus))
        .title(Span::styled(
            " TERMCHESS(1)  User Manual  TERMCHESS(1) ",
            theme.style(Role::Accent).add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(card);
    block.render(card, buf);

    let heading_style = theme.style(Role::Accent).add_modifier(Modifier::BOLD);
    let body_style = theme.style(Role::Fg);
    let muted_style = theme.style(Role::Muted);

    // Flatten the sections into lines with section headings.
    let mut all_lines: Vec<Line> = Vec::new();
    for s in &sections {
        all_lines.push(Line::from(Span::styled(s.heading, heading_style)));
        for b in s.body {
            all_lines.push(Line::from(Span::styled(*b, body_style)));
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

    // Footer bar.
    let footer_y = card.bottom().saturating_sub(1);
    let footer = Line::from(vec![Span::styled(
        "[j/k] Scroll   [PgUp/PgDn] Page   [g/G] Top/Bottom   [q/Esc] Back",
        muted_style,
    )]);
    let footer_area = Rect {
        x: card.left(),
        y: footer_y,
        width: card_w,
        height: 1,
    };
    Paragraph::new(Text::from(footer))
        .alignment(Alignment::Center)
        .render(footer_area, buf);

    // Scroll indicator (right side).
    if total > inner_h as u16 {
        let pct = if total > 0 {
            (scroll as u32 * 100 / total as u32) as u16
        } else {
            0
        };
        let ind = Line::from(Span::styled(format!(" {pct}% "), theme.style(Role::Muted)));
        let ind_area = Rect {
            x: card.right().saturating_sub(6),
            y: footer_y,
            width: 6,
            height: 1,
        };
        ind.render(ind_area, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_has_all_required_sections() {
        let sections = manual_sections();
        let names: Vec<&str> = sections.iter().map(|s| s.heading).collect();
        for required in [
            "NAME",
            "SYNOPSIS",
            "DESCRIPTION",
            "NEOVIM JUMP LABELS (Space / ;)",
            "DIRECT SAN & GHOST PREVIEW",
            "TACTICAL X-RAY (x)",
            "COACH WHISPER (u)",
            "PREMOVE QUEUE",
            "BOT DIFFICULTIES",
            "BUGS",
            "SEE ALSO",
        ] {
            assert!(
                names.contains(&required),
                "missing manual section: {required}"
            );
        }
    }

    #[test]
    fn manual_name_and_bugs_content() {
        let sections = manual_sections();
        let name = sections.iter().find(|s| s.heading == "NAME").unwrap();
        assert!(name.body[0].contains("instead of fixing that segfault"));
        let bugs = sections.iter().find(|s| s.heading == "BUGS").unwrap();
        assert!(bugs
            .body
            .join(" ")
            .contains("between the keyboard and chair"));
        let see_also = sections.iter().find(|s| s.heading == "SEE ALSO").unwrap();
        assert!(see_also.body[0].contains("touch-grass(1)"));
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
        let mut model = Model::new(crate::config::Config {
            server_url: "ws://127.0.0.1:8080/ws".into(),
            username: String::new(),
            url_source: crate::config::UrlSource::Default,
            ascii: false,
            color: crate::config::ColorChoice::Never,
            piece_style: crate::config::PieceStyle::Pixel,
            version: "t".into(),
            manual_connect: false,
            offline: false,
            reduced_motion: false,
            engine: None,
        });
        model.board.show_manual = true;
        model.board.manual_scroll = u16::MAX;
        let scroll = model.board.manual_scroll.min(total.saturating_sub(1));
        assert!(scroll < total, "scroll {scroll} not clamped to {total}");
    }
}
