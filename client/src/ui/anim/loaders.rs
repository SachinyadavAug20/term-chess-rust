//! Animated loading and matchmaking overlays.
//!
//! Render-only helpers that pulse on the normal render tick. All animation
//! state lives in the caller's `Model`; these functions just paint the
//! current frame. Respects `--reduced-motion` (static frames) and `NO_COLOR`.

use crate::ui::theme::{Role, UiPalette};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Padding, Widget};

/// Braille pulse frames for the bot-thinking indicator.
const PULSE: &[&str] = &["▁", "▃", "▅", "▇", "▅", "▃"];

/// Orbital spinner frames.
const SPINNER: &[char] = &['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];

/// Scan progress bar fill frames.
const SCAN: &[&str] = &[
    "[===       ]",
    "[======    ]",
    "[==========]",
    "[======    ]",
    "[===       ]",
];

/// Animated status tips shown during matchmaking.
const TIPS: &[&str] = &[
    "scanning open lobbies…",
    "rating opponents…",
    "negotiating time control…",
    "securing connection…",
    "almost there…",
];

/// Render a matchmaking search overlay: spinner + scanning bar + elapsed timer + tips.
pub fn render_matchmaking_search(
    buf: &mut Buffer,
    area: Rect,
    theme: &UiPalette,
    elapsed_s: u64,
    tick: u64,
    reduced_motion: bool,
) {
    Clear.render(area, buf);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.style(Role::Accent))
        .title(Span::styled(
            "matchmaking",
            theme.style(Role::Accent).add_modifier(Modifier::BOLD),
        ))
        .padding(Padding::symmetric(2, 1));
    let inner = block.inner(area);
    block.render(area, buf);

    let spinner = if reduced_motion {
        '●'
    } else {
        SPINNER[tick as usize % SPINNER.len()]
    };
    let scan = if reduced_motion {
        SCAN[2]
    } else {
        SCAN[tick as usize % SCAN.len()]
    };
    let tip = TIPS[(elapsed_s as usize) % TIPS.len()];

    let mins = elapsed_s / 60;
    let secs = elapsed_s % 60;
    let timer = format!("{mins:02}:{secs:02}");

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

    emit(
        buf,
        &mut yy,
        inner,
        Line::from(vec![
            Span::styled(
                spinner.to_string(),
                theme.style(Role::Accent).add_modifier(Modifier::BOLD),
            ),
            Span::styled("  searching for an opponent", theme.style(Role::Fg)),
        ]),
    );
    emit(
        buf,
        &mut yy,
        inner,
        Line::from(vec![
            Span::styled(scan, theme.style(Role::Secondary)),
            Span::styled(format!("  {timer}"), theme.style(Role::Muted)),
        ]),
    );
    emit(
        buf,
        &mut yy,
        inner,
        Line::from(Span::styled(format!("  {tip}"), theme.style(Role::Muted))),
    );
}

/// Render a subtle bot-thinking pulse inside the opponent card.
/// `thinking` is true only while the background bot thread is searching.
pub fn render_bot_thinking_pulse(
    buf: &mut Buffer,
    area: Rect,
    theme: &UiPalette,
    thinking: bool,
    tick: u64,
    reduced_motion: bool,
) {
    if !thinking {
        return;
    }
    let pulse = if reduced_motion {
        "▇"
    } else {
        PULSE[tick as usize % PULSE.len()]
    };
    let line = Line::from(vec![
        Span::styled("bot thinking ", theme.style(Role::Warn)),
        Span::styled(pulse, theme.style(Role::Warn).add_modifier(Modifier::BOLD)),
    ]);
    let rect = Rect {
        x: area.left(),
        y: area.top(),
        width: area.width.min(line.width() as u16),
        height: 1,
    };
    line.render(rect, buf);
}

/// Render the pre-match "VS" card flash (~400 ms, skippable).
pub fn render_vs_card(
    buf: &mut Buffer,
    area: Rect,
    theme: &UiPalette,
    you: &str,
    opponent: &str,
    opponent_elo: u32,
) {
    Clear.render(area, buf);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.style(Role::Accent))
        .title(Span::styled(
            "versus",
            theme.style(Role::Accent).add_modifier(Modifier::BOLD),
        ))
        .padding(Padding::symmetric(2, 1));
    let inner = block.inner(area);
    block.render(area, buf);

    let line = Line::from(vec![
        Span::styled(you, theme.style(Role::Fg).add_modifier(Modifier::BOLD)),
        Span::styled(" (White)  ", theme.style(Role::Muted)),
        Span::styled("vs", theme.style(Role::Accent).add_modifier(Modifier::BOLD)),
        Span::styled("  ", theme.style(Role::Muted)),
        Span::styled(opponent, theme.style(Role::Fg).add_modifier(Modifier::BOLD)),
        Span::styled(format!(" ({opponent_elo})"), theme.style(Role::Secondary)),
    ]);
    let rect = Rect {
        x: inner.left(),
        y: inner.top(),
        width: inner.width.min(line.width() as u16),
        height: 1,
    };
    line.render(rect, buf);
}
