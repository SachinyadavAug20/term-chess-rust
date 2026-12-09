//! Minimal full-screen startup splash.
//!
//! Centered TERMCHESS emblem revealed row-by-row with a single horizontal
//! amber glint sweep. Skippable on any key/click. Honours --reduced-motion,
//! --no-splash and NO_COLOR by completing instantly.

use std::time::Instant;

const EMBLEM: &[&str] = &[
    "              TERMCHESS              ",
    "        terminal chess · 16×16 hd    ",
    "                                      ",
    "   ╭────╮          ╭────╮             ",
    "   │ ╔╗ │   K N I G   │   │ ╔╗ │   K I N G   │",
    "   │ ╚╝ │          │   │ ╚╝ │          │",
];

const GLINT: &[char] = &['░', '▒', '▓', '█'];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SplashPhase {
    Emblem,
    Glint,
    BootBar,
    Done,
}

#[derive(Debug, Clone)]
pub struct SplashModel {
    pub active: bool,
    started_at: Option<Instant>,
    duration_ms: u64,
    phase: SplashPhase,
    skipped: bool,
}

impl Default for SplashModel {
    fn default() -> Self {
        Self {
            active: false,
            started_at: None,
            duration_ms: 250,
            phase: SplashPhase::Emblem,
            skipped: false,
        }
    }
}

impl SplashModel {
    pub fn start(&mut self) {
        if self.active {
            return;
        }
        self.active = true;
        self.started_at = Some(Instant::now());
        self.phase = SplashPhase::Emblem;
        self.skipped = false;
    }

    pub fn is_active(&self) -> bool {
        self.active && !self.is_done()
    }

    pub fn is_done(&self) -> bool {
        self.skipped
            || self
                .started_at
                .is_some_and(|s| s.elapsed().as_millis() >= self.duration_ms as u128)
    }

    pub fn skip(&mut self) {
        self.skipped = true;
        self.phase = SplashPhase::Done;
    }

    pub fn tick(&mut self) {
        if !self.active || self.is_done() {
            return;
        }
        let started = self.started_at.expect("splash started");
        let elapsed = started.elapsed().as_millis() as u64;
        let total = self.duration_ms;
        let third = total / 3;
        self.phase = if elapsed < third {
            SplashPhase::Emblem
        } else if elapsed < third * 2 {
            SplashPhase::Glint
        } else if elapsed < total {
            SplashPhase::BootBar
        } else {
            SplashPhase::Done
        };
    }

    pub fn revealed_rows(&self) -> usize {
        if self.skipped {
            return EMBLEM.len();
        }
        let started = match self.started_at {
            Some(s) => s,
            None => return 0,
        };
        let elapsed = started.elapsed().as_millis() as u64;
        let third = self.duration_ms / 3;
        if elapsed >= third {
            return EMBLEM.len();
        }
        (((elapsed as f64 / third as f64) * (EMBLEM.len() as f64)).round() as usize)
            .clamp(0, EMBLEM.len())
    }

    pub fn glint_x(&self, width: usize) -> Option<usize> {
        if self.phase != SplashPhase::Glint {
            return None;
        }
        let started = self.started_at?;
        let elapsed = started.elapsed().as_millis() as u64;
        let third = self.duration_ms / 3;
        let into_glint = elapsed.saturating_sub(third).max(1);
        let progress = into_glint as f64 / third as f64;
        Some(((progress * width as f64) as usize).clamp(0, width.saturating_sub(1)))
    }
}

pub fn render_splash(
    buf: &mut ratatui::buffer::Buffer,
    area: ratatui::layout::Rect,
    splash: &SplashModel,
    theme: &crate::ui::theme::UiPalette,
    tick: u64,
) {
    use ratatui::style::Modifier;
    use ratatui::text::{Line, Span};
    use ratatui::widgets::{Clear, Widget};

    Clear.render(area, buf);

    // Center the emblem vertically in the full area.
    let rows = splash.revealed_rows();
    let start_y = area.top() + area.height.saturating_sub(rows as u16 + 3) / 2;
    let width = area.width as usize;
    let mut yy = start_y;
    for (i, line) in EMBLEM.iter().enumerate() {
        if i >= rows || yy >= area.bottom() {
            break;
        }
        let mut spans: Vec<Span> =
            vec![Span::styled(*line, theme.style(crate::ui::theme::Role::Fg))];
        if let Some(gx) = splash.glint_x(width) {
            if gx < line.len() {
                let ch = GLINT[tick as usize % GLINT.len()];
                spans.push(Span::styled(
                    ch.to_string(),
                    theme
                        .style(crate::ui::theme::Role::Warn)
                        .add_modifier(Modifier::BOLD),
                ));
            }
        }
        let x = area.left() + (area.width.saturating_sub(line.len() as u16)) / 2;
        let rect = ratatui::layout::Rect {
            x,
            y: yy,
            width: area.width,
            height: 1,
        };
        Line::from(spans).render(rect, buf);
        yy += 1;
    }

    // Single boot bar line below the emblem.
    if matches!(splash.phase, SplashPhase::BootBar | SplashPhase::Done) || splash.skipped {
        let bar_y = start_y + rows as u16 + 1;
        if bar_y < area.bottom() {
            let filled = if splash.skipped { 10 } else { 6 };
            let bar: String = std::iter::repeat("█")
                .take(filled)
                .chain(std::iter::repeat("░").take(10 - filled))
                .collect();
            let text = format!("[{bar}] initializing engine · sprites · terminal graphics");
            let x = area.left() + (area.width.saturating_sub(text.len() as u16)) / 2;
            let rect = ratatui::layout::Rect {
                x,
                y: bar_y,
                width: area.width.min(text.len() as u16),
                height: 1,
            };
            Line::from(Span::styled(
                text,
                theme.style(crate::ui::theme::Role::Secondary),
            ))
            .render(rect, buf);
        }
    }

    // Skip hint at bottom.
    let hy = area.bottom().saturating_sub(1);
    if hy > yy && hy < area.bottom() {
        Line::from(Span::styled(
            "  press any key to skip",
            theme.style(crate::ui::theme::Role::Muted),
        ))
        .render(
            ratatui::layout::Rect {
                x: area.left(),
                y: hy,
                width: area.width,
                height: 1,
            },
            buf,
        );
    }
}
