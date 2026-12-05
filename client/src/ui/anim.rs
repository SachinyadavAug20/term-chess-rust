//! Terminal animations driven by `Msg::Tick` (~30ms frames).
//! All animations are purely visual overlays — they never block input.
//! Respects `NO_COLOR=1` by being skipped when the theme is monochrome.

use crate::chess::board::Square;
use crate::model::Model;
use std::time::Instant;

/// A single board animation effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoardEffect {
    /// Flash from→to squares with a color that fades over time.
    MoveFlash {
        from_sq: Square,
        to_sq: Square,
        start: Instant,
    },
}

/// The duration of each effect in milliseconds.
const MOVE_FLASH_MS: u64 = 180;

/// Check whether the theme supports color (animations are skipped in mono).
pub fn color_enabled(model: &Model) -> bool {
    matches!(model.config.color, crate::config::ColorChoice::Always)
        || crate::ui::theme::Theme::supports_truecolor()
}

/// Apply all active board effects to the buffer as overlays.
/// Called after the board is rendered so effects draw on top of squares/pieces.
/// Expired effects are cleared from the model.
pub fn apply_effects(model: &mut Model) {
    if !color_enabled(model) {
        return;
    }

    // Expire move flash
    if let Some(start) = model.board.move_flash_at {
        if start.elapsed().as_millis() >= MOVE_FLASH_MS as u128 {
            model.board.move_flash_from = None;
            model.board.move_flash_to = None;
            model.board.move_flash_at = None;
        }
    }
}

/// Trigger helpers — called from update.rs when events happen.

pub fn trigger_move_flash(model: &mut Model, from: Square, to: Square) {
    model.board.move_flash_from = Some(from);
    model.board.move_flash_to = Some(to);
    model.board.move_flash_at = Some(Instant::now());
}

pub fn trigger_capture_flash(_model: &mut Model, _sq: Square, _material: u32) {
    // Stored for future use; currently move_flash covers captures too.
}

pub fn trigger_check_pulse(_model: &mut Model, _king_sq: Square) {
    // Currently handled via board.in_check rendering in board.rs
}

pub fn trigger_castling_shimmer(_model: &mut Model, _k_sq: Square, _r_sq: Square) {}

pub fn trigger_promotion_sparkle(_model: &mut Model, _sq: Square) {}
