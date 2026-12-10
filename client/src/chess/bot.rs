//! Offline chess bot: negamax + alpha-beta + quiescence search with
//! numerically stable Softmax sampling over root move scores.
//!
//! All move generation and legality come from [`shakmaty`] via [`Engine`],
//! so the bot can never play an illegal move. Pure logic: no IO, no
//! network. A full search is well under 50 ms in release builds.

use shakmaty::{Chess, Move, Position};

use crate::chess::board::{Board, Color, Square};
use crate::chess::engine::{color_from_sh, from_sh, kind_from_role, Engine};
use crate::chess::input::MoveCandidate;

const MATE: i32 = 30_000;
const INF: i32 = 32_000;

/// Difficulty levels: search depth + softmax temperature (cp).
#[derive(Debug, Clone, Copy)]
pub struct Difficulty {
    pub depth: u8,
    pub temp_cp: f32,
}

impl Difficulty {
    /// Map an opponent id (from the lobby) to a difficulty.
    ///
    /// * `Easy` (~700)   — depth 1, temp 220.0  (natural, beginner-friendly)
    /// * `Medium` (~1150) — depth 2, temp 90.0   (balanced sparring partner)
    /// * `Hard` (~1600)  — depth 3, temp 28.0   (punishes blunders)
    /// * `Master` (~2000) — depth 3, temp 6.0   (near-deterministic)
    pub fn for_opponent(name: &str) -> Self {
        match name {
            "easy" => Difficulty {
                depth: 1,
                temp_cp: 220.0,
            },
            "medium" => Difficulty {
                depth: 2,
                temp_cp: 90.0,
            },
            "hard" => Difficulty {
                depth: 3,
                temp_cp: 28.0,
            },
            _ => Difficulty {
                depth: 3,
                temp_cp: 6.0,
            },
        }
    }
}

/// An offline bot that samples moves via softmax over root move scores.
pub struct OfflineBot {
    /// The opponent id the bot is playing as ("easy" … "master").
    pub name: String,
    /// The color the bot plays.
    pub color: Color,
    rng_seed: u64,
    /// Optional external UCI engine binary (config `--engine`).
    pub engine_path: Option<std::path::PathBuf>,
}

impl OfflineBot {
    /// Create a new bot for `color` with the given opponent `name`.
    pub fn new(name: &str, color: Color) -> Self {
        Self {
            name: name.to_string(),
            color,
            rng_seed: 0x9E37_79B9_7F4A_7C15,
            engine_path: None,
        }
    }

    /// Attach an optional external UCI engine path (`--engine <path>`).
    pub fn with_engine(mut self, path: Option<std::path::PathBuf>) -> Self {
        self.engine_path = path;
        self
    }

    /// Pick the best move for the bot from a UI [`Board`].
    pub fn pick_move(&mut self, board: &Board) -> Option<MoveCandidate> {
        let engine = Engine::from_fen_or_start(&board.to_simple_fen());
        if engine.turn() != self.color {
            return None;
        }
        let mv = self.pick_engine_move_from(&engine)?;
        Some(move_to_candidate(mv))
    }

    /// Pick the best move for the bot from a full FEN string.
    pub fn pick_engine_move(&mut self, fen: &str) -> Option<Move> {
        let engine = Engine::from_fen_or_start(fen);
        self.pick_engine_move_from(&engine)
    }

    /// Pick the best move for an already-parsed engine position using
    /// softmax-sampled negamax at the opponent's difficulty.
    pub fn pick_engine_move_from(&mut self, engine: &Engine) -> Option<Move> {
        let difficulty = Difficulty::for_opponent(&self.name);
        self.pick_softmax_move(engine, difficulty.depth, difficulty.temp_cp)
    }

    /// Pick a move via numerically stable Softmax with Temperature (in cp).
    /// Scores every legal root move with alpha-beta at `depth`, then samples
    /// so the bot plays human-like chess instead of an unbeatable wall or
    /// random blunders.
    pub fn pick_softmax_move(&mut self, engine: &Engine, depth: u8, temp_cp: f32) -> Option<Move> {
        let moves: Vec<Move> = engine.legal_moves();
        if moves.is_empty() {
            return None;
        }
        let mut scored: Vec<(i32, Move)> = Vec::with_capacity(moves.len());
        for m in moves {
            let Some(child) = play(&engine.pos, m) else {
                continue;
            };
            let score = -negamax(&child, depth.saturating_sub(1) as i32, -INF, INF, 1);
            scored.push((score, m));
        }
        if scored.is_empty() {
            return None;
        }
        let best = scored.iter().map(|(s, _)| *s).max().unwrap();

        // Deterministic near-best at very low temperature.
        if temp_cp <= 10.0 {
            return scored
                .iter()
                .filter(|(s, _)| *s >= best - 25)
                .map(|(_, m)| *m)
                .next();
        }

        // Numerically stable cumulative sampling over softmax weights.
        let weights: Vec<f32> = scored
            .iter()
            .map(|(s, _)| ((*s - best) as f32 / temp_cp).exp())
            .collect();
        let total: f32 = weights.iter().sum();
        if total <= 0.0 {
            return scored.into_iter().max_by_key(|(s, _)| *s).map(|(_, m)| m);
        }

        let rng = self.next_rand();
        let mut r = (rng as f64 / u64::MAX as f64) as f32 * total;
        for (i, w) in weights.iter().enumerate() {
            r -= w;
            if r <= 0.0 {
                return Some(scored[i].1);
            }
        }
        Some(scored.last().unwrap().1)
    }

    /// Enumerate all legal moves for `self.color` on `board`.
    pub fn legal_moves(&self, board: &Board) -> Vec<MoveCandidate> {
        let engine = Engine::from_fen_or_start(&board.to_simple_fen());
        if engine.turn() != self.color {
            return Vec::new();
        }
        engine
            .legal_moves()
            .into_iter()
            .map(move_to_candidate)
            .collect()
    }

    fn next_rand(&mut self) -> u64 {
        // xorshift64*
        let mut x = self.rng_seed;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng_seed = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}

fn move_to_candidate(m: Move) -> MoveCandidate {
    let from = m.from().map(from_sh).unwrap_or(Square(0));
    let to = match m {
        Move::Castle { king, rook } => {
            let rank = king.rank().to_u32() as u8;
            let file = if rook > king { 6 } else { 2 };
            Square(rank * 8 + file)
        }
        _ => from_sh(m.to()),
    };
    MoveCandidate {
        from,
        to,
        promotion: m.promotion().map(kind_from_role),
    }
}

fn role_value(role: shakmaty::Role) -> i32 {
    match role {
        shakmaty::Role::Pawn => 100,
        shakmaty::Role::Knight => 320,
        shakmaty::Role::Bishop => 330,
        shakmaty::Role::Rook => 500,
        shakmaty::Role::Queen => 900,
        shakmaty::Role::King => 20_000,
    }
}

/// MVV-LVA style move ordering: captures first (victim value minus attacker
/// value), then promotions.
fn order_moves(moves: &mut [Move]) {
    moves.sort_by_key(|m| {
        let mut score = 0i32;
        if let Some(victim) = m.capture() {
            score += role_value(victim) * 10;
            score -= role_value(m.role());
        }
        if let Some(promo) = m.promotion() {
            score += role_value(promo);
        }
        -score
    });
}

fn negamax(pos: &Chess, depth: i32, mut alpha: i32, beta: i32, ply: i32) -> i32 {
    if pos.is_checkmate() {
        return -MATE + ply;
    }
    if pos.is_stalemate() || pos.is_insufficient_material() {
        return 0;
    }
    if depth == 0 {
        return quiesce(pos, alpha, beta, 0);
    }
    let mut moves = pos.legal_moves().to_vec();
    if moves.is_empty() {
        return if pos.is_check() { -MATE + ply } else { 0 };
    }
    order_moves(&mut moves);
    let mut best = -INF;
    for m in moves {
        let Some(next) = play(pos, m) else {
            continue;
        };
        let score = -negamax(&next, depth - 1, -beta, -alpha, ply + 1);
        if score > best {
            best = score;
        }
        if score > alpha {
            alpha = score;
        }
        if alpha >= beta {
            break;
        }
    }
    best
}

fn quiesce(pos: &Chess, mut alpha: i32, beta: i32, depth: i32) -> i32 {
    let stand = evaluate(pos);
    if depth >= 4 {
        return stand;
    }
    if stand >= beta {
        return beta;
    }
    if stand > alpha {
        alpha = stand;
    }
    let mut moves: Vec<Move> = pos
        .legal_moves()
        .into_iter()
        .filter(|m| m.capture().is_some() || m.promotion().is_some())
        .collect();
    order_moves(&mut moves);
    for m in moves {
        let Some(next) = play(pos, m) else {
            continue;
        };
        let score = -quiesce(&next, -beta, -alpha, depth + 1);
        if score >= beta {
            return beta;
        }
        if score > alpha {
            alpha = score;
        }
    }
    alpha
}

/// Static evaluation from the side-to-move's point of view: material plus
/// compact piece-square tables.
fn evaluate(pos: &Chess) -> i32 {
    let side = color_from_sh(pos.turn());
    let mut score = 0i32;
    for index in 0..64u32 {
        let sq = shakmaty::Square::new(index);
        let Some(piece) = pos.board().piece_at(sq) else {
            continue;
        };
        let sign = if color_from_sh(piece.color) == side {
            1
        } else {
            -1
        };
        let mut value = role_value(piece.role);
        value += engine_pst(piece.role, sq, color_from_sh(piece.color));
        score += sign * value;
    }
    score
}

/// Classic middlegame piece-square tables from White's point of view
/// (rank 8 first): center pawns, developed knights/bishops, castled king.
const PAWN_PST: [i32; 64] = [
    0, 0, 0, 0, 0, 0, 0, 0, //
    50, 50, 50, 50, 50, 50, 50, 50, //
    10, 10, 20, 30, 30, 20, 10, 10, //
    5, 5, 10, 25, 25, 10, 5, 5, //
    0, 0, 0, 20, 20, 0, 0, 0, //
    5, -5, -10, 0, 0, -10, -5, 5, //
    5, 10, 10, -20, -20, 10, 10, 5, //
    0, 0, 0, 0, 0, 0, 0, 0,
];

const KNIGHT_PST: [i32; 64] = [
    -50, -40, -30, -30, -30, -30, -40, -50, //
    -40, -20, 0, 0, 0, 0, -20, -40, //
    -30, 0, 10, 15, 15, 10, 0, -30, //
    -30, 5, 15, 20, 20, 15, 5, -30, //
    -30, 0, 15, 20, 20, 15, 0, -30, //
    -30, 5, 10, 15, 15, 10, 5, -30, //
    -40, -20, 0, 5, 5, 0, -20, -40, //
    -50, -40, -30, -30, -30, -30, -40, -50,
];

const BISHOP_PST: [i32; 64] = [
    -20, -10, -10, -10, -10, -10, -10, -20, //
    -10, 0, 0, 0, 0, 0, 0, -10, //
    -10, 0, 5, 10, 10, 5, 0, -10, //
    -10, 5, 5, 10, 10, 5, 5, -10, //
    -10, 0, 10, 10, 10, 10, 0, -10, //
    -10, 10, 10, 10, 10, 10, 10, -10, //
    -10, 5, 0, 0, 0, 0, 5, -10, //
    -20, -10, -10, -10, -10, -10, -10, -20,
];

const ROOK_PST: [i32; 64] = [
    0, 0, 0, 0, 0, 0, 0, 0, //
    5, 10, 10, 10, 10, 10, 10, 5, //
    -5, 0, 0, 0, 0, 0, 0, -5, //
    -5, 0, 0, 0, 0, 0, 0, -5, //
    -5, 0, 0, 0, 0, 0, 0, -5, //
    -5, 0, 0, 0, 0, 0, 0, -5, //
    -5, 0, 0, 0, 0, 0, 0, -5, //
    0, 0, 0, 5, 5, 0, 0, 0,
];

const QUEEN_PST: [i32; 64] = [
    -20, -10, -10, -5, -5, -10, -10, -20, //
    -10, 0, 0, 0, 0, 0, 0, -10, //
    -10, 0, 5, 5, 5, 5, 0, -10, //
    -5, 0, 5, 5, 5, 5, 0, -5, //
    0, 0, 5, 5, 5, 5, 0, -5, //
    -10, 5, 5, 5, 5, 5, 0, -10, //
    -10, 0, 5, 0, 0, 0, 0, -10, //
    -20, -10, -10, -5, -5, -10, -10, -20,
];

const KING_PST: [i32; 64] = [
    -30, -40, -40, -50, -50, -40, -40, -30, //
    -30, -40, -40, -50, -50, -40, -40, -30, //
    -30, -40, -40, -50, -50, -40, -40, -30, //
    -30, -40, -40, -50, -50, -40, -40, -30, //
    -20, -30, -30, -40, -40, -30, -30, -20, //
    -10, -20, -20, -20, -20, -20, -20, -10, //
    20, 20, 0, 0, 0, 0, 20, 20, //
    20, 30, 10, 0, 0, 10, 30, 20,
];

fn engine_pst(role: shakmaty::Role, sq: shakmaty::Square, color: Color) -> i32 {
    let index = if color == Color::White {
        (7 - sq.rank().to_u32() as usize) * 8 + sq.file().to_u32() as usize
    } else {
        sq.rank().to_u32() as usize * 8 + sq.file().to_u32() as usize
    };
    match role {
        shakmaty::Role::Pawn => PAWN_PST[index],
        shakmaty::Role::Knight => KNIGHT_PST[index],
        shakmaty::Role::Bishop => BISHOP_PST[index],
        shakmaty::Role::Rook => ROOK_PST[index],
        shakmaty::Role::Queen => QUEEN_PST[index],
        shakmaty::Role::King => KING_PST[index],
    }
}

fn play(pos: &Chess, m: Move) -> Option<Chess> {
    pos.clone().play(m).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

    #[test]
    fn easy_produces_varied_legal_moves() {
        let engine = Engine::from_fen(START).unwrap();
        let legal = engine.legal_moves();
        let mut seen: Vec<Move> = Vec::new();
        for seed in 0..12u64 {
            let mut bot = OfflineBot::new("easy", Color::White);
            bot.rng_seed = seed;
            let m = bot
                .pick_engine_move_from(&engine)
                .expect("easy should always move");
            assert!(legal.contains(&m), "easy picked illegal move {m:?}");
            if !seen.contains(&m) {
                seen.push(m);
            }
        }
        assert!(
            seen.len() >= 4,
            "easy should vary moves across seeds, got {:?}",
            seen
        );
    }

    #[test]
    fn easy_completes_under_50ms() {
        let engine = Engine::from_fen(START).unwrap();
        let start = std::time::Instant::now();
        let mut bot = OfflineBot::new("easy", Color::White);
        let _ = bot.pick_engine_move_from(&engine);
        assert!(
            start.elapsed().as_millis() < 50,
            "easy search too slow: {:?}",
            start.elapsed()
        );
    }

    #[test]
    fn master_captures_hanging_queen() {
        // White queen on d5 is completely undefended; Black rook on d8.
        let fen = "3r2k1/5ppp/8/3Q4/8/8/5PPP/6K1 b - - 0 1";
        let engine = Engine::from_fen(fen).unwrap();
        let mut bot = OfflineBot::new("master", Color::Black);
        let m = bot
            .pick_engine_move_from(&engine)
            .expect("master must move");
        let applied = engine.apply(m).unwrap();
        assert_eq!(
            applied.capture,
            Some(crate::chess::board::PieceKind::Queen),
            "master must capture the hanging queen, played {}",
            applied.san
        );
        assert_eq!(applied.to, Square::from_alg("d5").unwrap());
    }

    #[test]
    fn medium_also_captures_hanging_queen() {
        let fen = "3r2k1/5ppp/8/3Q4/8/8/5PPP/6K1 b - - 0 1";
        let engine = Engine::from_fen(fen).unwrap();
        let mut bot = OfflineBot::new("medium", Color::Black);
        let m = bot
            .pick_engine_move_from(&engine)
            .expect("medium must move");
        let applied = engine.apply(m).unwrap();
        assert_eq!(
            applied.capture,
            Some(crate::chess::board::PieceKind::Queen),
            "medium must capture the hanging queen, played {}",
            applied.san
        );
    }

    #[test]
    fn bot_never_returns_illegal_move() {
        let engine = Engine::from_fen(START).unwrap();
        let legal = engine.legal_moves();
        let mut bot = OfflineBot::new("hard", Color::White);
        for _ in 0..8 {
            let m = bot.pick_engine_move_from(&engine).unwrap();
            assert!(legal.contains(&m), "illegal move selected: {m:?}");
        }
    }

    #[test]
    fn difficulties_are_distinct() {
        let easy = Difficulty::for_opponent("easy");
        let master = Difficulty::for_opponent("master");
        assert!(easy.depth < master.depth);
        assert!(easy.temp_cp > master.temp_cp);
    }
}
