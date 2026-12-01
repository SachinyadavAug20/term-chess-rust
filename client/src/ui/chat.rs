//! Chat widget: 200-message ring, unread badge, auto-scroll, system messages,
//! per-user colour hash, local timestamps. Render-only.

use crate::model::{ChatMessage, Model};
use crate::ui::theme::{Role, Theme};
use crate::ui::widgets::{frame, wrap, GlyphSet};
use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::Widget;

/// The chat widget renders the message ring, draft input, and unread badge.
pub struct ChatWidget;

const CHAT_DRAFT_HEIGHT: u16 = 3;

impl ChatWidget {
    pub fn render(buf: &mut Buffer, area: Rect, model: &Model, theme: &Theme, focused: bool) {
        let glyphs = GlyphSet::from_config(model.config.ascii);
        let inner = frame(
            buf,
            area,
            Some("chat"),
            theme.style(if focused { Role::Accent } else { Role::Bg }),
        );

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Min(0),
                Constraint::Length(1),
                Constraint::Length(CHAT_DRAFT_HEIGHT),
            ])
            .split(inner);

        // Messages (rendered bottom-up from scroll offset)
        let chat = &model.board.chat;
        let msgs: Vec<_> = chat.messages.iter().rev().collect();
        let visible_count = (chunks[0].height as usize).saturating_sub(1);
        let start = chat.scroll_offset.min(msgs.len());

        let mut lines: Vec<Line> = Vec::new();
        for i in 0..visible_count {
            let idx = start + i;
            if idx >= msgs.len() {
                break;
            }
            let msg = &msgs[msgs.len() - 1 - idx];
            let line = render_chat_message(msg, theme);
            lines.push(line);
        }

        // Unread badge
        if chat.unread_count > 0 {
            let badge = format!(" {} unread ", chat.unread_count);
            lines.push(Line::from(Span::styled(badge, theme.style(Role::Warn))));
        }

        for (i, line) in lines.iter().enumerate() {
            if i >= chunks[0].height as usize {
                break;
            }
            let rect = Rect {
                x: chunks[0].left(),
                y: chunks[0].top() + i as u16,
                width: chunks[0].width,
                height: 1,
            };
            line.render(rect, buf);
        }

        // Draft input
        let draft_prefix = if focused { "> " } else { "  " };
        let draft_text = format!("{}{}", draft_prefix, chat.draft);
        let draft_style = if focused {
            theme.style(Role::Fg)
        } else {
            theme.style(Role::Muted)
        };
        let glyph_hint = if glyphs == GlyphSet::Unicode {
            "↵"
        } else {
            "Enter"
        };
        let draft_with_hint = format!("{} ({})", draft_text, glyph_hint);
        let draft_line = Line::from(Span::styled(draft_with_hint, draft_style));
        let draft_rect = Rect {
            x: chunks[2].left(),
            y: chunks[2].top(),
            width: chunks[2].width,
            height: 1,
        };
        draft_line.render(draft_rect, buf);

        // Mode indicator
        let mode_text = match model.board.focus {
            crate::model::FocusMode::Board => "board",
            crate::model::FocusMode::Chat => "chat",
            crate::model::FocusMode::Command => "command",
        };
        let mode_color = match model.board.focus {
            crate::model::FocusMode::Board => Role::Success,
            crate::model::FocusMode::Chat => Role::Accent,
            crate::model::FocusMode::Command => Role::Warn,
        };
        let mode_line = Line::from(Span::styled(
            format!(" [{}] ", mode_text),
            theme.style(mode_color),
        ));
        let mode_rect = Rect {
            x: chunks[1].left(),
            y: chunks[1].top(),
            width: chunks[1].width,
            height: 1,
        };
        mode_line.render(mode_rect, buf);
    }
}

fn render_chat_message<'a>(msg: &'a ChatMessage, theme: &'a Theme) -> Line<'a> {
    let ts = format_timestamp(msg.timestamp);
    let user_part = if let Some(u) = &msg.user {
        let color = user_color_hash(u);
        let style = theme
            .style(Role::Fg)
            .fg(ratatui::style::Color::Rgb(color.0, color.1, color.2));
        Span::styled(format!("{ts} {u}: ",), style)
    } else {
        Span::styled(format!("{ts} system: ",), theme.style(Role::Muted))
    };
    let text_style = if msg.system {
        theme.style(Role::Muted)
    } else {
        theme.style(Role::Fg)
    };
    Line::from(vec![user_part, Span::styled(&msg.text, text_style)])
}

fn user_color_hash(user: &str) -> (u8, u8, u8) {
    let mut h: u32 = 0;
    for b in user.bytes() {
        h = h.wrapping_mul(31).wrapping_add(b as u32);
    }
    let colors = [
        (0xFF, 0x55, 0x55),
        (0x55, 0xFF, 0x55),
        (0x55, 0x55, 0xFF),
        (0xFF, 0xFF, 0x55),
        (0xFF, 0x55, 0xFF),
        (0x55, 0xFF, 0xFF),
        (0xFF, 0xA5, 0x55),
        (0xA5, 0x55, 0xFF),
    ];
    colors[(h as usize) % colors.len()]
}

fn format_timestamp(instant: std::time::Instant) -> String {
    // Local-style timestamp: use elapsed as a pseudo-timestamp since we don't
    // have wall-clock in the model. In production, store the wall time.
    let secs = instant.elapsed().as_secs();
    let mins = secs / 60;
    let secs = secs % 60;
    format!("{mins}:{secs:02}")
}

/// Wrap helper (shared).
pub fn wrap_text(text: &str, width: usize) -> Vec<String> {
    wrap(text, width)
}
