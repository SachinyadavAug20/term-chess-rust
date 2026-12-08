//! Post-render terminal animations powered by [`tachyonfx`].
//!
//! The pure update loop emits [`AnimEvent`]s; the runtime drains them and
//! spawns short-lived effects that draw on top of the already-rendered
//! board and modal buffers. Effects never block input and are skipped when
//! colour is disabled (`NO_COLOR` / monochrome theme).

use crate::model::{AnimEvent, Model};
use crate::ui::board;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;
use std::time::Duration;
use tachyonfx::{fx, EffectManager};

/// Landing glow on the from/to squares after a move.
const MOVE_GLOW_MS: u64 = 180;
/// Capture burst over the destination square.
const CAPTURE_BURST_MS: u64 = 260;
/// Total check pulse duration (ping-pong halves this per leg).
const CHECK_PULSE_MS: u64 = 380;
/// Castling / promotion shimmer duration.
const SHIMMER_MS: u64 = 240;
/// Modal entrance dissolve duration.
const MODAL_ENTRANCE_MS: u64 = 160;

/// Unique keys so a rapid sequence of events replaces stale effects rather
/// than stacking dozens of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum EffectKey {
    #[default]
    Capture,
    Check,
    Castle,
    Promotion,
    Modal,
}

/// Owns the `tachyonfx` effect manager for the render loop.
#[derive(Default)]
pub struct Effects {
    manager: EffectManager<EffectKey>,
}

impl Effects {
    pub fn new() -> Self {
        Self::default()
    }

    /// Turn queued [`AnimEvent`]s into timed effects anchored to their areas.
    pub fn spawn(&mut self, events: &[AnimEvent], screen: Rect, model: &Model) {
        if !color_enabled(model) || events.is_empty() {
            return;
        }
        let panel = crate::view::board_panel_rect(screen, model);
        for event in events {
            match *event {
                AnimEvent::Move { from, to } => {
                    let glow = Color::Rgb(0xFA, 0xCC, 0x15);
                    for sq in [from, to] {
                        if let Some(area) = board::square_rect(panel, model, sq) {
                            self.manager.add_effect(
                                fx::fade_from_fg(glow, Duration::from_millis(MOVE_GLOW_MS))
                                    .with_area(area),
                            );
                        }
                    }
                }
                AnimEvent::Capture { sq } => {
                    if let Some(area) = board::square_rect(panel, model, sq) {
                        let burst = fx::fade_from_fg(
                            Color::Rgb(0xEF, 0x44, 0x44),
                            Duration::from_millis(CAPTURE_BURST_MS),
                        )
                        .with_area(area);
                        self.manager.add_unique_effect(EffectKey::Capture, burst);
                    }
                }
                AnimEvent::Check { sq } => {
                    if let Some(area) = board::square_rect(panel, model, sq) {
                        let pulse = fx::ping_pong(fx::fade_from_fg(
                            Color::Rgb(0xEF, 0x44, 0x44),
                            Duration::from_millis(CHECK_PULSE_MS / 2),
                        ))
                        .with_area(area);
                        self.manager.add_unique_effect(EffectKey::Check, pulse);
                    }
                }
                AnimEvent::Castle { king, rook } => {
                    let shimmer = Color::Rgb(0xF5, 0x9E, 0x0B);
                    for sq in [king, rook] {
                        if let Some(area) = board::square_rect(panel, model, sq) {
                            let effect =
                                fx::fade_from_fg(shimmer, Duration::from_millis(SHIMMER_MS))
                                    .with_area(area);
                            self.manager.add_unique_effect(EffectKey::Castle, effect);
                        }
                    }
                }
                AnimEvent::Promotion { sq } => {
                    if let Some(area) = board::square_rect(panel, model, sq) {
                        let shimmer =
                            fx::hsl_shift_fg([40.0, 20.0, 20.0], Duration::from_millis(SHIMMER_MS))
                                .with_area(area);
                        self.manager
                            .add_unique_effect(EffectKey::Promotion, shimmer);
                    }
                }
                AnimEvent::Modal => {
                    if let Some(area) = crate::view::modal_rect(screen, model) {
                        let entrance =
                            fx::coalesce(Duration::from_millis(MODAL_ENTRANCE_MS)).with_area(area);
                        self.manager.add_unique_effect(EffectKey::Modal, entrance);
                    }
                }
            }
        }
    }

    /// Advance and draw every active effect over the rendered frame.
    pub fn process(&mut self, elapsed: Duration, buf: &mut Buffer, area: Rect) {
        self.manager.process_effects(elapsed, buf, area);
    }
}

/// Whether colour is enabled, in which case animations run.
pub fn color_enabled(model: &Model) -> bool {
    if matches!(model.config.color, crate::config::ColorChoice::Never) {
        return false;
    }
    if std::env::var("NO_COLOR").is_ok() {
        return false;
    }
    true
}
