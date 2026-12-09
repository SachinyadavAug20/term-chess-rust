//! Animation orchestration for the Match screen, Lobby, and Legend Picker.
//!
//! The pure update loop emits [`AnimEvent`]s; the runtime drains them and
//! spawns short-lived visual overlays (piece slides with knight arcs and
//! motion-blur trails, particle bursts and floating material badges, checked
//! king shake and `CHECK!` strip, logo sweep, skill-bar easing, cursor pulse
//! and matchmaking radar) plus [`tachyonfx`] buffer shaders.
//!
//! Nothing here blocks input: every animator is ticked once per frame and
//! expires on its own. Animations are skipped when motion is reduced or
//! colour is disabled.

use crate::chess::board::{Color as ChessColor, PieceKind, Square};
use crate::model::{AnimEvent, Model};
use crate::ui::board;
use crate::ui::theme::{Role, UiPalette};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color as RtColor, Modifier, Style};
use std::time::Duration;
use tachyonfx::{fx, EffectManager};

const MOVE_GLOW_MS: u64 = 180;
const CAPTURE_BURST_MS: u64 = 260;
const CHECK_PULSE_MS: u64 = 380;
const SHIMMER_MS: u64 = 240;
const MODAL_ENTRANCE_MS: u64 = 160;
const GLIDE_MS: u64 = 150;
const CASTLE_MS: u64 = 180;
const SHAKE_MS: u64 = 240;
const STRIP_MS: u64 = 500;
const HEADER_MS: u64 = 300;

const TRAIL_COLOUR: (u8, u8, u8) = (0xF5, 0x9E, 0x0B);
const GOLD: (u8, u8, u8) = (0xFA, 0xCC, 0x15);
const CRIMSON: (u8, u8, u8) = (0xDC, 0x26, 0x26);
const CRIMSON_BRIGHT: (u8, u8, u8) = (0xEF, 0x44, 0x44);

fn ease_out_cubic(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

// ===== tachyonfx buffer shaders =====

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum EffectKey {
    #[default]
    Capture,
    Check,
    Castle,
    Promotion,
    Modal,
}

#[derive(Default)]
pub struct Effects {
    manager: EffectManager<EffectKey>,
}

impl Effects {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn spawn(&mut self, events: &[AnimEvent], screen: Rect, model: &Model) {
        if events.is_empty() {
            return;
        }
        let panel = crate::view::board_panel_rect(screen, model);
        for event in events {
            match *event {
                AnimEvent::Move { from, to, .. } => {
                    let glow = RtColor::Rgb(0xFA, 0xCC, 0x15);
                    for sq in [from, to] {
                        if let Some(area) = board::square_rect(panel, model, sq) {
                            self.manager.add_effect(
                                fx::fade_from_fg(glow, Duration::from_millis(MOVE_GLOW_MS))
                                    .with_area(area),
                            );
                        }
                    }
                }
                AnimEvent::Capture { sq, .. } => {
                    if let Some(area) = board::square_rect(panel, model, sq) {
                        self.manager.add_unique_effect(
                            EffectKey::Capture,
                            fx::fade_from_fg(
                                RtColor::Rgb(0xEF, 0x44, 0x44),
                                Duration::from_millis(CAPTURE_BURST_MS),
                            )
                            .with_area(area),
                        );
                    }
                }
                AnimEvent::Check { sq } => {
                    if let Some(area) = board::square_rect(panel, model, sq) {
                        self.manager.add_unique_effect(
                            EffectKey::Check,
                            fx::ping_pong(fx::fade_from_fg(
                                RtColor::Rgb(0xEF, 0x44, 0x44),
                                Duration::from_millis(CHECK_PULSE_MS / 2),
                            ))
                            .with_area(area),
                        );
                    }
                }
                AnimEvent::Castle { king, rook } => {
                    let shimmer = RtColor::Rgb(0xF5, 0x9E, 0x0B);
                    for sq in [king, rook] {
                        if let Some(area) = board::square_rect(panel, model, sq) {
                            self.manager.add_unique_effect(
                                EffectKey::Castle,
                                fx::fade_from_fg(shimmer, Duration::from_millis(SHIMMER_MS))
                                    .with_area(area),
                            );
                        }
                    }
                }
                AnimEvent::Promotion { sq } => {
                    if let Some(area) = board::square_rect(panel, model, sq) {
                        self.manager.add_unique_effect(
                            EffectKey::Promotion,
                            fx::hsl_shift_fg(
                                [40.0, 20.0, 20.0],
                                Duration::from_millis(SHIMMER_MS),
                            )
                            .with_area(area),
                        );
                    }
                }
                AnimEvent::Modal => {
                    if let Some(area) = crate::view::modal_rect(screen, model) {
                        self.manager.add_unique_effect(
                            EffectKey::Modal,
                            fx::coalesce(Duration::from_millis(MODAL_ENTRANCE_MS)).with_area(area),
                        );
                    }
                }
                AnimEvent::GameOver => {}
            }
        }
    }

    pub fn process(&mut self, elapsed: Duration, buf: &mut Buffer, area: Rect) {
        self.manager.process_effects(elapsed, buf, area);
    }
}

// ===== piece slide (glide, knight arc, motion-blur trails) =====

fn screen_rank(rank: u8, flipped: bool) -> f32 {
    let r = if flipped { rank } else { 7 - rank };
    r as f32
}

#[derive(Debug, Clone)]
pub struct Slide {
    pub from_file: u8,
    pub from_rank: u8,
    pub to_file: u8,
    pub to_rank: u8,
    pub kind: PieceKind,
    pub color: ChessColor,
    pub duration_ms: u64,
    pub elapsed_ms: u64,
    pub finished: bool,
}

impl Slide {
    pub fn progress(&self) -> f32 {
        if self.duration_ms == 0 {
            return 1.0;
        }
        ease_out_cubic((self.elapsed_ms as f32 / self.duration_ms as f32).clamp(0.0, 1.0))
    }

    pub fn pos(&self, flipped: bool) -> (f32, f32) {
        let p = self.progress();
        let file = self.from_file as f32 + (self.to_file as f32 - self.from_file as f32) * p;
        let from_r = screen_rank(self.from_rank, flipped);
        let to_r = screen_rank(self.to_rank, flipped);
        let base = from_r + (to_r - from_r) * p;
        let rank = if self.kind == PieceKind::Knight {
            base - (p * std::f32::consts::PI).sin() * 2.5
        } else {
            base
        };
        (file, rank)
    }

    pub fn trails(&self, flipped: bool) -> [(f32, f32, f32); 3] {
        let p = self.progress();
        let mut out = [(0.0, 0.0, 0.0); 3];
        for i in 0..3usize {
            let tp = (p - (i as f32 + 1.0) * 0.22).clamp(0.0, 1.0);
            let file = self.from_file as f32 + (self.to_file as f32 - self.from_file as f32) * tp;
            let from_r = screen_rank(self.from_rank, flipped);
            let to_r = screen_rank(self.to_rank, flipped);
            let rank = from_r + (to_r - from_r) * tp;
            out[i] = (file, rank, 1.0 - (i as f32) / 3.0);
        }
        out
    }
}

#[derive(Default)]
pub struct SlideAnimator {
    pub slides: Vec<Slide>,
}

impl SlideAnimator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn start(&mut self, from: Square, to: Square, kind: PieceKind, color: ChessColor) {
        self.slides.push(Slide {
            from_file: from.file(),
            from_rank: from.rank(),
            to_file: to.file(),
            to_rank: to.rank(),
            kind,
            color,
            duration_ms: GLIDE_MS,
            elapsed_ms: 0,
            finished: false,
        });
    }

    pub fn start_castle(&mut self, king: Square, rook: Square, color: ChessColor) {
        let rank = king.rank();
        let (kf, rf) = if king.file() < 4 { (2, 3) } else { (6, 5) };
        self.slides.push(Slide {
            from_file: king.file(), from_rank: rank, to_file: kf, to_rank: rank,
            kind: PieceKind::King, color, duration_ms: CASTLE_MS, elapsed_ms: 0, finished: false,
        });
        self.slides.push(Slide {
            from_file: rook.file(), from_rank: rank, to_file: rf, to_rank: rank,
            kind: PieceKind::Rook, color, duration_ms: CASTLE_MS, elapsed_ms: 0, finished: false,
        });
    }

    pub fn tick(&mut self, dt_ms: u64) {
        for s in &mut self.slides {
            if !s.finished {
                s.elapsed_ms = s.elapsed_ms.saturating_add(dt_ms);
                if s.elapsed_ms >= s.duration_ms {
                    s.finished = true;
                }
            }
        }
        self.slides.retain(|s| !s.finished);
    }

    pub fn is_active(&self) -> bool {
        !self.slides.is_empty()
    }

    pub fn render(&self, buf: &mut Buffer, panel: Rect, model: &Model, theme: &UiPalette) {
        let g = board::geometry(panel, model);
        if g.board_w == 0 || g.board_h == 0 {
            return;
        }
        let flipped = g.flipped;
        for s in &self.slides {
            let to_sq = Square(s.to_rank * 8 + s.to_file);
            let to_bg = square_bg_at(&g, to_sq.file(), to_sq.rank(), model);
            if let Some(area) = board::square_rect(panel, model, to_sq) {
                self.clear_square(buf, area, to_bg, theme);
            }
            let (file, rank) = s.pos(flipped);
            self.draw_piece(buf, &g, file, rank, s, model, theme);
            for (tf, tr, alpha) in s.trails(flipped) {
                self.draw_trail(buf, &g, tf, tr, alpha);
            }
        }
    }

    fn clear_square(&self, buf: &mut Buffer, area: Rect, bg: RtColor, theme: &UiPalette) {
        for dy in 0..area.height {
            for dx in 0..area.width {
                let pos = ratatui::layout::Position::from((area.left() + dx, area.top() + dy));
                if let Some(cell) = buf.cell_mut(pos) {
                    cell.set_symbol(" ");
                    cell.set_style(theme.style(Role::Bg).bg(bg));
                }
            }
        }
    }

    fn draw_piece(&self, buf: &mut Buffer, g: &board::BoardGeometry, file: f32, rank: f32, s: &Slide, model: &Model, theme: &UiPalette) {
        let piece = crate::chess::board::Piece { kind: s.kind, color: s.color };
        let bg = square_bg_at(g, file as u8, rank as u8, model);
        let cell_w = g.cell_w.max(1);
        let cell_h = g.cell_h.max(1);
        let x = (g.board_x as f32 + file * cell_w as f32).round() as u16;
        let y = (g.board_y as f32 + rank * cell_h as f32).round() as u16;
        let area = Rect::new(x, y, cell_w, cell_h).intersection(buf.area);
        if area.width == 0 || area.height == 0 {
            return;
        }
        crate::ui::pieces::render_piece_to_square(buf, area, &piece, bg, theme);
    }

    fn draw_trail(&self, buf: &mut Buffer, g: &board::BoardGeometry, file: f32, rank: f32, alpha: f32) {
        let x = (g.board_x as f32 + file * g.cell_w as f32).round() as u16;
        let y = (g.board_y as f32 + rank * g.cell_h as f32).round() as u16;
        let pos = ratatui::layout::Position::from((x, y));
        if x < buf.area.right() && y < buf.area.bottom() {
            if let Some(cell) = buf.cell_mut(pos) {
                cell.set_symbol("\u{2593}");
                let dimmed = ((TRAIL_COLOUR.0 as f32 * alpha) as u8,
                              (TRAIL_COLOUR.1 as f32 * alpha) as u8,
                              (TRAIL_COLOUR.2 as f32 * alpha) as u8);
                cell.set_style(Style::new().fg(RtColor::Rgb(dimmed.0, dimmed.1, dimmed.2)).add_modifier(Modifier::BOLD));
            }
        }
    }
}

fn square_bg_at(g: &board::BoardGeometry, file: u8, rank: u8, model: &Model) -> RtColor {
    let palette = model.board.board_skin.palette();
    let is_light = ((7 - rank) as i32 + file as i32) % 2 == 0;
    let base = if is_light { palette.light } else { palette.dark };
    RtColor::Rgb(base.0, base.1, base.2)
}

// ===== physics-driven ASCII particle engine (deterministic xorshift64 PRNG) =====

pub struct XorShift64 {
    state: u64,
}

impl XorShift64 {
    pub fn new(seed: u64) -> Self {
        let mut s = Self { state: seed.wrapping_add(0x9E37_79B9_7F4A_7C15) };
        if s.state == 0 {
            s.state = 1;
        }
        s
    }
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }
    pub fn next_f32(&mut self) -> f32 {
        (self.next_u64() as f64 / u64::MAX as f64) as f32
    }
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + self.next_f32() * (hi - lo)
    }
}

pub struct Particle {
    pub x: f32, pub y: f32, pub vx: f32, pub vy: f32, pub gravity: f32,
    pub life_ms: f32, pub max_life_ms: f32,
    pub glyph_ramp: &'static [char], pub color: (u8, u8, u8),
}

pub struct FloatLabel {
    pub text: String, pub x: f32, pub y: f32, pub vy: f32,
    pub life_ms: f32, pub max_life_ms: f32, pub color: (u8, u8, u8),
}

pub struct Firework {
    pub x: f32, pub y: f32, pub vy: f32, pub exploded: bool, pub burst: Vec<Particle>,
}

const CAPTURE_DURATION_MS: f32 = 300.0;
const FLOAT_DURATION_MS: f32 = 450.0;
const PROMOTION_DURATION_MS: f32 = 320.0;

fn profile(value: u32) -> (usize, &'static [char], (u8, u8, u8)) {
    match value {
        1 => (10, &['*', '+', '\u{00B7}', '.'], (0xF5, 0x9E, 0x0B)),
        3 => (16, &['/', '\\', '*', '+', 'x', '\u{00B7}'], (0xE5, 0xE5, 0xE5)),
        5 => (22, &['#', '=', '*', '+', '\u{00B7}'], (0xD4, 0xD4, 0xD8)),
        _ => (30, &['*', '+', 'x', 'o', '.', '~'], (0xEF, 0x44, 0x44)),
    }
}

pub struct ParticleSystem {
    pub particles: Vec<Particle>,
    pub float_labels: Vec<FloatLabel>,
    pub fireworks: Vec<Firework>,
    pub reduced_motion: bool,
    seed: u64,
}

impl Default for ParticleSystem {
    fn default() -> Self {
        Self::new()
    }
}

impl ParticleSystem {
    pub fn new() -> Self {
        Self { particles: Vec::new(), float_labels: Vec::new(), fireworks: Vec::new(), reduced_motion: false, seed: 0x1C4A_3F6B_8D2E_5A1C }
    }

    pub fn set_reduced_motion(&mut self, v: bool) {
        self.reduced_motion = v;
    }

    pub fn spawn_capture(&mut self, sq: Square, value: u32, panel: Rect, model: &Model) {
        if self.reduced_motion {
            return;
        }
        let Some(area) = board::square_rect(panel, model, sq) else {
            return;
        };
        let cx = (area.left() + area.width / 2) as f32;
        let cy = (area.top() + area.height / 2) as f32;
        let (count, glyphs, base) = profile(value);
        let mut rng = XorShift64::new(self.seed.wrapping_add(value as u64 * 0x1F123B5D));
        self.seed = self.seed.wrapping_mul(0x1F123B5D).wrapping_add(1);
        for _ in 0..count {
            let angle = rng.range(0.0, 6.2831853);
            let speed = rng.range(0.15, 0.55);
            self.particles.push(Particle {
                x: cx, y: cy,
                vx: angle.cos() * speed, vy: -angle.sin() * speed,
                gravity: 0.0012,
                life_ms: rng.range(200.0, CAPTURE_DURATION_MS),
                max_life_ms: CAPTURE_DURATION_MS,
                glyph_ramp: glyphs, color: base,
            });
        }
        if value >= 5 {
            self.spawn_float_label(sq, value, panel, model);
        }
    }

    fn spawn_float_label(&mut self, sq: Square, value: u32, panel: Rect, model: &Model) {
        let Some(area) = board::square_rect(panel, model, sq) else {
            return;
        };
        self.float_labels.push(FloatLabel {
            text: format!("+{}", value),
            x: (area.left() + area.width / 2) as f32,
            y: area.top() as f32,
            vy: -0.012,
            life_ms: FLOAT_DURATION_MS,
            max_life_ms: FLOAT_DURATION_MS,
            color: GOLD,
        });
    }

    pub fn spawn_promotion(&mut self, sq: Square, panel: Rect, model: &Model) {
        if self.reduced_motion {
            return;
        }
        let Some(area) = board::square_rect(panel, model, sq) else {
            return;
        };
        let cx = (area.left() + area.width / 2) as f32;
        let cy = area.top() as f32;
        let mut rng = XorShift64::new(self.seed.wrapping_add(0xC0FFEE));
        self.seed = self.seed.wrapping_add(1);
        for _ in 0..12 {
            let angle = rng.range(0.0, 6.2831853);
            let radius = rng.range(1.0, 3.0);
            self.particles.push(Particle {
                x: cx, y: cy,
                vx: angle.cos() * radius * 0.02, vy: -0.05,
                gravity: 0.0,
                life_ms: PROMOTION_DURATION_MS,
                max_life_ms: PROMOTION_DURATION_MS,
                glyph_ramp: &['+', '*', '\u{00B7}'],
                color: RtColor::Rgb(GOLD.0, GOLD.1, GOLD.2),
            });
        }
        self.particles.push(Particle {
            x: cx, y: cy, vx: 0.0, vy: -0.04, gravity: 0.0,
            life_ms: PROMOTION_DURATION_MS,
            max_life_ms: PROMOTION_DURATION_MS,
            glyph_ramp: &['\u{2502}', '\u{2503}', ':', '*'],
            color: RtColor::Rgb(GOLD.0, GOLD.1, GOLD.2),
        });
    }

    pub fn spawn_fireworks(&mut self, area: Rect) {
        if self.reduced_motion {
            return;
        }
        let mut rng = XorShift64::new(self.seed);
        self.seed = self.seed.wrapping_add(1);
        for _ in 0..6 {
            let x = rng.range(area.left() as f32 + 2.0, area.right() as f32 - 2.0);
            self.fireworks.push(Firework {
                x, y: area.bottom() as f32,
                vy: -rng.range(0.04, 0.09),
                exploded: false, burst: Vec::new(),
            });
        }
    }

    pub fn tick(&mut self, dt_ms: u64) {
        let dt = dt_ms as f32;
        for p in &mut self.particles {
            p.x += p.vx * dt; p.y += p.vy * dt; p.vy += p.gravity * dt;
            p.life_ms = (p.life_ms - dt).max(0.0);
        }
        self.particles.retain(|p| p.life_ms > 0.0);
        for l in &mut self.float_labels {
            l.y += l.vy * dt; l.life_ms = (l.life_ms - dt).max(0.0);
        }
        self.float_labels.retain(|l| l.life_ms > 0.0);
        for f in &mut self.fireworks {
            if !f.exploded {
                f.y += f.vy * dt;
                if f.vy > 0.0 || f.y <= 4.0 {
                    f.exploded = true;
                    let mut rng = XorShift64::new(0xDEAD_BEEF_CAFE);
                    for _ in 0..14 {
                        let angle = rng.range(0.0, 6.2831853);
                        let speed = rng.range(0.2, 0.6);
                        f.burst.push(Particle {
                            x: f.x, y: f.y,
                            vx: angle.cos() * speed, vy: -angle.sin() * speed,
                            gravity: 0.001,
                            life_ms: rng.range(250.0, 700.0),
                            max_life_ms: 700.0,
                            glyph_ramp: &['*', '+', 'x', 'o', '.', '~'],
                            color: RtColor::Rgb(0xFA, 0xCC, 0x15),
                        });
                    }
                }
            }
        }
        for f in &mut self.fireworks {
            for p in &mut f.burst {
                p.x += p.vx * dt; p.y += p.vy * dt; p.vy += p.gravity * dt;
                p.life_ms = (p.life_ms - dt).max(0.0);
            }
        }
        self.fireworks.retain(|f| !f.exploded || !f.burst.is_empty());
    }

    pub fn is_active(&self) -> bool {
        !self.particles.is_empty() || !self.float_labels.is_empty() || !self.fireworks.is_empty()
    }

    pub fn render(&self, buf: &mut Buffer, _panel: Rect, _model: &Model, _theme: &UiPalette, modal: Option<Rect>) {
        self.draw_particles(buf, modal);
        self.draw_labels(buf, modal);
        self.draw_fireworks(buf, modal);
    }

    fn draw_particles(&self, buf: &mut Buffer, modal: Option<Rect>) {
        for p in &self.particles {
            let x = p.x.round() as u16;
            let y = p.y.round() as u16;
            if x >= buf.area.right() || y >= buf.area.bottom() {
                continue;
            }
            if let Some(m) = modal {
                if x >= m.left() && x < m.right() && y >= m.top() && y < m.bottom() {
                    continue;
                }
            }
            if let Some(cell) = buf.cell_mut(ratatui::layout::Position::from((x, y))) {
                let idx = ((p.max_life_ms - p.life_ms) / p.max_life_ms.max(1.0)
                    * (p.glyph_ramp.len() as f32 - 1.0)) as usize;
                let ch = p.glyph_ramp[idx.clamp(0, p.glyph_ramp.len() - 1)];
                cell.set_symbol(&ch.to_string());
                let a = (p.life_ms / p.max_life_ms.max(1.0)).clamp(0.0, 1.0);
                cell.set_style(Style::new().fg(RtColor::Rgb(
                    (p.color.0 as f32 * a) as u8,
                    (p.color.1 as f32 * a) as u8,
                    (p.color.2 as f32 * a) as u8,
                )));
            }
        }
    }

    fn draw_labels(&self, buf: &mut Buffer, modal: Option<Rect>) {
        for l in &self.float_labels {
            let x = l.x.round() as u16;
            let y = l.y.round() as u16;
            if x >= buf.area.right() || y >= buf.area.bottom() {
                continue;
            }
            if let Some(m) = modal {
                if x >= m.left() && x < m.right() && y >= m.top() && y < m.bottom() {
                    continue;
                }
            }
            let a = (l.life_ms / l.max_life_ms.max(1.0)).clamp(0.0, 1.0);
            for (i, ch) in l.text.chars().enumerate() {
                let xx = x + i as u16;
                if xx >= buf.area.right() {
                    continue;
                }
                if let Some(cell) = buf.cell_mut(ratatui::layout::Position::from((xx, y))) {
                    cell.set_symbol(&ch.to_string());
                    cell.set_style(Style::new().fg(RtColor::Rgb(
                        (l.color.0 as f32 * a) as u8,
                        (l.color.1 as f32 * a) as u8,
                        (l.color.2 as f32 * a) as u8,
                    )).add_modifier(Modifier::BOLD));
                }
            }
        }
    }

    fn draw_fireworks(&self, buf: &mut Buffer, modal: Option<Rect>) {
        for f in &self.fireworks {
            let draw = |x: f32, y: f32, ch: char| {
                let x = x.round() as u16;
                let y = y.round() as u16;
                if x >= buf.area.right() || y >= buf.area.bottom() {
                    return;
                }
                if let Some(m) = modal {
                    if x >= m.left() && x < m.right() && y >= m.top() && y < m.bottom() {
                        return;
                    }
                }
                if let Some(cell) = buf.cell_mut(ratatui::layout::Position::from((x, y))) {
                    cell.set_symbol(&ch.to_string());
                    cell.set_style(Style::new().fg(RtColor::Rgb(0xFA, 0xCC, 0x15)));
                }
            };
            if !f.exploded {
                draw(f.x, f.y, '|');
            }
            for p in &f.burst {
                draw(p.x, p.y, p.glyph_ramp[0]);
            }
        }
    }
}

// ===== checked king shake, CHECK! strip, Game Over header =====

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderKind {
    Checkmate,
    Stalemate,
    Timeout,
}

impl HeaderKind {
    pub fn lines(self) -> [&'static str; 3] {
        match self {
            HeaderKind::Checkmate => [" CHECKMATE ", "  -+-   -+-  ", " KING CAPTURED "],
            HeaderKind::Stalemate => [" STALEMATE  ", "   ===   ===  ", "   DRAWN GAME   "],
            HeaderKind::Timeout => ["  TIME OUT   ", "   ----   ----  ", " CLOCK EXPIRED "],
        }
    }
}

pub struct CheckShake { pub sq: Square, pub elapsed_ms: u64, pub active: bool }
pub struct CheckStrip { pub elapsed_ms: u64, pub active: bool }
pub struct GameOverHeader { pub kind: HeaderKind, pub elapsed_ms: u64, pub active: bool }

pub struct BannerAnimator {
    pub shake: Option<CheckShake>,
    pub strip: Option<CheckStrip>,
    pub header: Option<GameOverHeader>,
}

impl BannerAnimator {
    pub fn new() -> Self {
        Self { shake: None, strip: None, header: None }
    }

    pub fn start_check(&mut self, sq: Square) {
        self.shake = Some(CheckShake { sq, elapsed_ms: 0, active: true });
    }
    pub fn start_strip(&mut self) {
        self.strip = Some(CheckStrip { elapsed_ms: 0, active: true });
    }
    pub fn start_header(&mut self, kind: HeaderKind) {
        self.header = Some(GameOverHeader { kind, elapsed_ms: 0, active: true });
    }
    pub fn skip_header(&mut self) {
        if let Some(h) = &mut self.header {
            h.elapsed_ms = HEADER_MS;
            h.active = false;
        }
    }
    pub fn tick(&mut self, dt_ms: u64) {
        if let Some(s) = &mut self.shake {
            if s.active {
                s.elapsed_ms = s.elapsed_ms.saturating_add(dt_ms);
                if s.elapsed_ms >= SHAKE_MS {
                    s.active = false;
                }
            }
        }
        if let Some(s) = &mut self.strip {
            if s.active {
                s.elapsed_ms = s.elapsed_ms.saturating_add(dt_ms);
                if s.elapsed_ms >= STRIP_MS {
                    s.active = false;
                }
            }
        }
        if let Some(h) = &mut self.header {
            if h.active {
                h.elapsed_ms = h.elapsed_ms.saturating_add(dt_ms);
                if h.elapsed_ms >= HEADER_MS {
                    h.active = false;
                }
            }
        }
    }
    pub fn is_active(&self) -> bool {
        self.shake.is_some_and(|s| s.active)
            || self.strip.is_some_and(|s| s.active)
            || self.header.is_some_and(|h| h.active)
    }

    pub fn render_board(&self, buf: &mut Buffer, panel: Rect, model: &Model, _theme: &UiPalette) {
        if let Some(s) = &self.shake {
            if s.active {
                self.render_shake(buf, panel, model, s);
            }
        }
        if let Some(s) = &self.strip {
            if s.active {
                self.render_strip(buf, panel, s);
            }
        }
    }

    pub fn render_header(&self, buf: &mut Buffer, header_modal: Option<Rect>) {
        let Some(h) = &self.header else { return };
        if !h.active {
            return;
        }
        let Some(m) = header_modal else { return };
        self.render_header_inner(buf, m, h);
    }

    fn render_shake(&self, buf: &mut Buffer, panel: Rect, model: &Model, s: &CheckShake) {
        let _g = board::geometry(panel, model);
        let crimson = if (s.elapsed_ms / 60) % 2 == 0 { CRIMSON } else { CRIMSON_BRIGHT };
        if let Some(area) = board::square_rect(panel, model, s.sq) {
            let phase = (s.elapsed_ms / 50) % 4;
            let offset: i16 = match phase { 0 => 1, 1 => -1, 2 => 1, _ => 0 };
            let ox = (area.left() as i32 + offset as i32).clamp(0, buf.area.right() as i32 - 1) as u16;
            let oy = area.top();
            if ox < buf.area.right() && oy < buf.area.bottom() {
                if let Some(cell) = buf.cell_mut(ratatui::layout::Position::from((ox, oy))) {
                    cell.set_symbol("\u{25BC}");
                    cell.set_style(Style::new().fg(RtColor::Rgb(crimson.0, crimson.1, crimson.2)).add_modifier(Modifier::BOLD));
                }
            }
            for x in area.left()..area.right() {
                for y in [area.top(), area.bottom().saturating_sub(1)] {
                    if x < buf.area.right() && y < buf.area.bottom() {
                        if let Some(cell) = buf.cell_mut(ratatui::layout::Position::from((x, y))) {
                            if cell.symbol().is_empty() || cell.symbol() == " " {
                                cell.set_symbol("!");
                                cell.set_style(Style::new().fg(RtColor::Rgb(crimson.0, crimson.1, crimson.2)));
                            }
                        }
                    }
                }
            }
        }
    }

    fn render_strip(&self, buf: &mut Buffer, panel: Rect, s: &CheckStrip) {
        let chevron = match (s.elapsed_ms / 120) % 3 { 0 => ">", 1 => ">>", _ => ">>>" };
        let text = format!(" {} CHECK! {}", chevron, chevron);
        let y = panel.bottom();
        if y >= buf.area.bottom() {
            return;
        }
        let x = panel.left() + panel.width.saturating_sub(text.len() as u16) / 2;
        for (i, ch) in text.chars().enumerate() {
            let xx = x + i as u16;
            if xx >= buf.area.right() {
                break;
            }
            if let Some(cell) = buf.cell_mut(ratatui::layout::Position::from((xx, y))) {
                cell.set_symbol(&ch.to_string());
                cell.set_style(Style::new().fg(RtColor::Rgb(CRIMSON_BRIGHT.0, CRIMSON_BRIGHT.1, CRIMSON_BRIGHT.2)).add_modifier(Modifier::BOLD));
            }
        }
    }

    fn render_header_inner(&self, buf: &mut Buffer, m: Rect, h: &GameOverHeader) {
        let progress = (h.elapsed_ms as f32 / HEADER_MS as f32).clamp(0.0, 1.0);
        let total_chars: usize = h.kind.lines().iter().map(|l| l.len()).sum();
        let revealed = (progress * total_chars as f32) as usize;
        let mut emitted = 0usize;
        for (line_idx, line) in h.kind.lines().iter().enumerate() {
            let y = m.top() + 2 + line_idx as u16;
            if y >= m.bottom() || y >= buf.area.bottom() {
                continue;
            }
            let x = m.left() + (m.width.saturating_sub(line.len() as u16)) / 2;
            for (ch_idx, ch) in line.chars().enumerate() {
                if emitted >= revealed {
                    break;
                }
                let xx = x + ch_idx as u16;
                if xx >= m.right() || xx >= buf.area.right() {
                    continue;
                }
                if let Some(cell) = buf.cell_mut(ratatui::layout::Position::from((xx, y))) {
                    cell.set_symbol(&ch.to_string());
                    cell.set_style(Style::new().fg(RtColor::Rgb(CRIMSON_BRIGHT.0, CRIMSON_BRIGHT.1, CRIMSON_BRIGHT.2)).add_modifier(Modifier::BOLD));
                }
                emitted += 1;
            }
        }
    }
}

// ===== lobby: skill-bar easing, cursor pulse, matchmaking radar =====

pub struct SkillBarEase {
    pub prev: [f32; 4], pub target: [f32; 4],
    pub elapsed_ms: u64, pub duration_ms: u64, pub finished: bool,
}

impl SkillBarEase {
    pub fn new(prev: [f32; 4], target: [f32; 4]) -> Self {
        Self { prev, target, elapsed_ms: 0, duration_ms: 220, finished: prev == target }
    }
    pub fn values(&self) -> [f32; 4] {
        if self.finished {
            return self.target;
        }
        let p = ease_out_cubic(self.elapsed_ms as f32 / self.duration_ms as f32).clamp(0.0, 1.0);
        let mut out = [0.0; 4];
        for i in 0..4 {
            out[i] = self.prev[i] + (self.target[i] - self.prev[i]) * p;
        }
        out
    }
}

pub struct CursorPulse { pub elapsed_ms: u64 }
pub struct MatchmakingRadar { pub elapsed_ms: u64 }

pub struct LobbyFx {
    pub skill: Option<SkillBarEase>,
    pub cursor: CursorPulse,
    pub radar: MatchmakingRadar,
    pub reduced_motion: bool,
}

impl LobbyFx {
    pub fn new(reduced_motion: bool) -> Self {
        Self { skill: None, cursor: CursorPulse { elapsed_ms: 0 }, radar: MatchmakingRadar { elapsed_ms: 0 }, reduced_motion }
    }

    pub fn set_reduced_motion(&mut self, v: bool) {
        self.reduced_motion = v;
    }

    pub fn start_skill_ease(&mut self, prev: [f32; 4], target: [f32; 4]) {
        if self.reduced_motion {
            self.skill = Some(SkillBarEase::new(target, target));
            return;
        }
        self.skill = Some(SkillBarEase::new(prev, target));
    }

    pub fn tick(&mut self, dt_ms: u64) {
        self.cursor.elapsed_ms = self.cursor.elapsed_ms.saturating_add(dt_ms);
        self.radar.elapsed_ms = self.radar.elapsed_ms.saturating_add(dt_ms);
        if let Some(s) = &mut self.skill {
            if !s.finished {
                s.elapsed_ms = s.elapsed_ms.saturating_add(dt_ms);
                if s.elapsed_ms >= 220 {
                    s.finished = true;
                }
            }
        }
    }

    pub fn is_active(&self) -> bool {
        self.skill.is_some_and(|s| !s.finished)
    }

    pub fn skill_values(&self) -> Option<[f32; 4]> {
        self.skill.as_ref().map(|s| s.values())
    }

    pub fn render_cursor_marker(&self, buf: &mut Buffer, x: u16, y: u16, active: bool) {
        if !active {
            return;
        }
        let breath = ((self.cursor.elapsed_ms as f32 / 400.0).sin() * 0.5 + 0.5).clamp(0.0, 1.0);
        let brightness = (200.0 * breath + 55.0) as u8;
        if let Some(cell) = buf.cell_mut(ratatui::layout::Position::from((x, y))) {
            cell.set_symbol("▸");
            cell.set_style(Style::new().fg(RtColor::Rgb(0xFA, brightness, 0x15)).add_modifier(Modifier::BOLD));
        }
    }

    pub fn render_radar(&self, buf: &mut Buffer, x: u16, y: u16, searching: bool) {
        if !searching {
            return;
        }
        let spin = ["⠋","⠙","⠹","⠸","⠼","⠴","⠦","⠧","⠇","⠏"];
        let ch = spin[((self.radar.elapsed_ms / 80) as usize) % spin.len()];
        let dots = match (self.radar.elapsed_ms / 400) % 3 { 0 => ".", 1 => "..", _ => "..." };
        let text = format!("[=   ] {} {ch}", dots);
        for (i, c) in text.chars().enumerate() {
            let xx = x + i as u16;
            if xx >= buf.area.right() || y >= buf.area.bottom() {
                continue;
            }
            if let Some(cell) = buf.cell_mut(ratatui::layout::Position::from((xx, y))) {
                cell.set_symbol(&c.to_string());
                cell.set_style(Style::new().fg(RtColor::Rgb(0xF5, 0x9E, 0x0B)));
            }
        }
    }
}

// ===== master orchestrator =====

pub struct AnimManager {
    pub effects: Effects,
    pub slides: SlideAnimator,
    pub particles: ParticleSystem,
    pub banners: BannerAnimator,
    pub lobby: LobbyFx,
}

impl AnimManager {
    pub fn new(reduced_motion: bool) -> Self {
        Self {
            effects: Effects::new(),
            slides: SlideAnimator::new(),
            particles: ParticleSystem::new(),
            banners: BannerAnimator::new(),
            lobby: LobbyFx::new(reduced_motion),
        }
    }

    pub fn set_reduced_motion(&mut self, v: bool) {
        self.particles.set_reduced_motion(v);
        self.lobby.set_reduced_motion(v);
    }

    pub fn spawn(&mut self, events: &[AnimEvent], screen: Rect, model: &Model) {
        self.lobby.set_reduced_motion(model.config.reduced_motion);
        self.particles.set_reduced_motion(model.config.reduced_motion);
        self.effects.spawn(events, screen, model);
        for event in events {
            match *event {
                AnimEvent::Move { from, to, kind, color } => {
                    self.slides.start(from, to, kind, color);
                }
                AnimEvent::Capture { sq, value } => {
                    let panel = crate::view::board_panel_rect(screen, model);
                    self.particles.spawn_capture(sq, value, panel, model);
                }
                AnimEvent::Check { sq } => {
                    self.banners.start_check(sq);
                    self.banners.start_strip();
                }
                AnimEvent::Castle { king, rook } => {
                    self.slides.start_castle(king, rook, crate::chess::board::Color::White);
                }
                AnimEvent::Promotion { sq } => {
                    let panel = crate::view::board_panel_rect(screen, model);
                    self.particles.spawn_promotion(sq, panel, model);
                }
                AnimEvent::Modal => {}
                AnimEvent::GameOver => {
                    let kind = match model.board.game_over.reason.to_lowercase().as_str() {
                        r if r.contains("stalemate") => HeaderKind::Stalemate,
                        r if r.contains("time") => HeaderKind::Timeout,
                        _ => HeaderKind::Checkmate,
                    };
                    self.banners.start_header(kind);
                }
            }
        }
    }

    pub fn tick(&mut self, dt_ms: u64) {
        self.slides.tick(dt_ms);
        self.particles.tick(dt_ms);
        self.banners.tick(dt_ms);
        self.lobby.tick(dt_ms);
    }

    pub fn is_active(&self) -> bool {
        self.slides.is_active()
            || self.particles.is_active()
            || self.banners.is_active()
            || self.lobby.is_active()
    }

    pub fn render_board_fx(&self, buf: &mut Buffer, panel: Rect, model: &Model, theme: &UiPalette) {
        self.slides.render(buf, panel, model, theme);
        self.banners.render_board(buf, panel, model, theme);
    }

    pub fn render_overlay_fx(
        &mut self,
        buf: &mut Buffer,
        screen: Rect,
        dt: Duration,
        model: &Model,
        theme: &UiPalette,
        header_modal: Option<Rect>,
    ) {
        self.particles.render(buf, screen, model, theme, header_modal);
        self.banners.render_header(buf, header_modal);
        let _ = (screen, dt, model, theme);
        self.effects.process(Duration::from_millis(16), buf, screen);
    }
}
