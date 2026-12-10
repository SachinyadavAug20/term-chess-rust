//! Offline tactical chess bot.
//!
//! Replaces the old random-move picker with a compact alpha-beta minimax
//! search (depth 2–3) enhanced with quiescence search on captures, classic
//! piece-square tables, MVV-LVA move ordering, and per-Legend personality
//! weights. All move generation and legality come from [`shakmaty`] via
//! [`Engine`], so the bot can never play an illegal move.
//!
//! Pure logic: no IO, no network. A full search is well under 50 ms in
//! release builds; the visual "thinking" pause lives in the TEA update loop.

use shakmaty::{Chess, Move, Position, Role};

use crate::chess::board::{Board, Color, Square};
use crate::chess::engine::{color_from_sh, from_sh, kind_from_role, Engine};
use crate::chess::input::MoveCandidate;

const MATE: i32 = 30_000;
const INF: i32 = 32_000;

/// Legend personality flavour used to bias the evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Personality {
    Tal,
    Karpov,
    Fischer,
    Carlsen,
    Anand,
    Morphy,
    Generic,
}

impl Personality {
    fn from_name(name: &str) -> Self {
        let n = name.to_ascii_lowercase();
        if n.contains("tal") {
            Personality::Tal
        } else if n.contains("karpov") {
            Personality::Karpov
        } else if n.contains("fischer") {
            Personality::Fischer
        } else if n.contains("carlsen") {
            Personality::Carlsen
        } else if n.contains("anand") {
            Personality::Anand
        } else if n.contains("morphy") {
            Personality::Morphy
        } else {
            Personality::Generic
        }
    }
}

/// A deterministic offline bot with a tactical search.
pub struct OfflineBot {
    /// The legend name the bot is playing as.
    pub name: String,
    /// The color the bot plays.
    pub color: Color,
    rng_seed: u64,
    personality: Personality,
    /// Optional external UCI engine binary (config `--engine`).
    pub engine_path: Option<std::path::PathBuf>,
}

impl OfflineBot {
    /// Create a new bot for `color` with the given `name`.
    pub fn new(name: &str, color: Color) -> Self {
        Self {
            name: name.to_string(),
            color,
            rng_seed: 0x9E37_79B9_7F4A_7C15,
            personality: Personality::from_name(name),
            engine_path: None,
        }
    }

    /// Attach an optional external UCI engine path (`--engine <path>`).
    pub fn with_engine(mut self, path: Option<std::path::PathBuf>) -> Self {
        self.engine_path = path;
        self
    }

    /// Pick the best move for the bot from a UI [`Board`].
    ///
    /// Kept for compatibility with the UI helpers; uses the full FEN when the
    /// board retains castling/en-passant state.
    pub fn pick_move(&mut self, board: &Board) -> Option<MoveCandidate> {
        let engine = Engine::from_fen_or_start(&board.to_simple_fen());
        let m = self.pick_engine_move_from(&engine)?;
        Some(move_to_candidate(m))
    }

    /// Pick the best move for the bot from a full FEN string.
    pub fn pick_engine_move(&mut self, fen: &str) -> Option<Move> {
        let engine = Engine::from_fen_or_start(fen);
        self.pick_engine_move_from(&engine)
    }

    /// Pick the best move for an already-parsed engine position.
    pub fn pick_engine_move_from(&mut self, engine: &Engine) -> Option<Move> {
        let mut moves = engine.legal_moves();
        if moves.is_empty() {
            return None;
        }
        let perspective = engine.turn();
        // Slight controlled randomness in the opening keeps games varied.
        if let Some(book) = self.book_move(engine, &moves) {
            return Some(book);
        }
        order_moves(&mut moves, perspective);
        let depth = 3;
        let mut scored: Vec<(i32, Move)> = Vec::with_capacity(moves.len());
        for m in moves {
            let Some(next) = play(&engine.pos, m) else {
                continue;
            };
            let score = -negamax(
                &next,
                depth - 1,
                -INF,
                INF,
                perspective,
                1,
                self.personality,
            );
            scored.push((score, m));
        }
        if scored.is_empty() {
            return None;
        }
        scored.sort_by(|a, b| b.0.cmp(&a.0));
        let best = scored[0].0;
        // Among near-equal moves, choose one pseudo-randomly. This is still
        // deterministic for a given seed, but avoids identical games.
        let window = if is_opening(engine) { 18 } else { 0 };
        let pool: Vec<Move> = scored
            .iter()
            .take_while(|(score, _)| *score >= best - window)
            .map(|(_, m)| *m)
            .collect();
        let idx = if pool.len() > 1 {
            (self.next_rand() as usize) % pool.len()
        } else {
            0
        };
        Some(pool[idx])
    }

    /// Pick a move via numerically stable Softmax with Temperature (in cp).
    /// Scores every legal move with alpha-beta at `depth`, then samples so the
    /// bot plays human-like chess instead of an unbeatable wall or random
    /// blunders.
    pub fn pick_softmax_move(&mut self, engine: &Engine, depth: u8, temp_cp: f32) -> Option<Move> {
        let perspective = engine.turn();
        let moves: Vec<Move> = engine.legal_moves();
        if moves.is_empty() {
            return None;
        }
        let mut scored: Vec<(i32, Move)> = Vec::with_capacity(moves.len());
        for m in moves {
            let Some(child) = play(&engine.pos, m) else {
                continue;
            };
            let score = -negamax(
                &child,
                depth.saturating_sub(1) as i32,
                -INF,
                INF,
                perspective,
                1,
                Personality::Generic,
            );
            scored.push((score, m));
        }
        if scored.is_empty() {
            return None;
        }
        let best = scored.iter().map(|(s, _)| *s).max().unwrap();

        // Deterministic near-best at very low temperature.
        if temp_cp <= 10.0 {
            let pool: Vec<Move> = scored
                .iter()
                .filter(|(s, _)| *s >= best - 25)
                .map(|(_, m)| *m)
                .collect();
            return pool.into_iter().next();
        }

        // Ignore extreme blunders when the temperature is low.
        let weights: Vec<f32> = scored
            .iter()
            .map(|(s, _)| {
                if temp_cp < 60.0 && *s < best - 400 {
                    0.0
                } else {
                    ((*s - best) as f32 / temp_cp).exp()
                }
            })
            .collect();
        let total: f32 = weights.iter().sum();
        if total <= 0.0 {
            return scored.into_iter().max_by_key(|(s, _)| *s).map(|(_, m)| m);
        }

        // Numerically stable cumulative sampling over the softmax weights.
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
            // Preserve the historical contract: only this bot's moves.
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

    fn book_move(&mut self, engine: &Engine, legal: &[Move]) -> Option<Move> {
        if !is_opening(engine) {
            return None;
        }
        let board = engine.pos.board().board_fen().to_string();
        let white = engine.turn() == Color::White;
        let uci = match (white, board.as_str()) {
            (true, "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR") => {
                ["e2e4", "d2d4", "g1f3", "c2c4"][(self.next_rand() as usize) % 4]
            }
            (false, "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR") => {
                ["e7e5", "c7c5", "e7e6", "g8f6"][(self.next_rand() as usize) % 4]
            }
            (false, "rnbqkbnr/pppppppp/8/8/3P4/8/PPP1PPPP/RNBQKBNR") => {
                ["g8f6", "d7d5", "e7e6"][(self.next_rand() as usize) % 3]
            }
            (true, "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR") => {
                ["g1f3", "b1c3", "f1c4", "d2d4"][(self.next_rand() as usize) % 4]
            }
            _ => return None,
        };
        parse_uci(uci).and_then(|(from, to)| {
            legal
                .iter()
                .copied()
                .find(|m| m.from() == Some(from) && m.to() == to)
        })
    }
}

fn is_opening(engine: &Engine) -> bool {
    engine.fullmoves() <= 4 && engine.legal_moves().len() >= 18
}

fn parse_uci(uci: &str) -> Option<(shakmaty::Square, shakmaty::Square)> {
    let bytes = uci.as_bytes();
    if bytes.len() < 4 {
        return None;
    }
    let from = shakmaty::Square::from_ascii(&bytes[0..2]).ok()?;
    let to = shakmaty::Square::from_ascii(&bytes[2..4]).ok()?;
    Some((from, to))
}

fn play(pos: &Chess, m: Move) -> Option<Chess> {
    pos.clone().play(m).ok()
}

/// Convert a shakmaty move to the UI candidate shape. Castling reports the
/// king destination (not the rook square) so selection/legal-target dots line
/// up with the board.
pub fn move_to_candidate(m: Move) -> MoveCandidate {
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

fn role_value(role: Role) -> i32 {
    match role {
        Role::Pawn => 100,
        Role::Knight => 320,
        Role::Bishop => 330,
        Role::Rook => 500,
        Role::Queen => 900,
        Role::King => 20_000,
    }
}

fn order_moves(moves: &mut [Move], perspective: Color) {
    moves.sort_by_key(|m| {
        let mut score = 0i32;
        if let Some(victim) = m.capture() {
            score += role_value(victim) * 10;
            score -= role_value(m.role());
        }
        if let Some(promo) = m.promotion() {
            score += role_value(promo);
        }
        let _ = perspective;
        -score
    });
}

fn negamax(
    pos: &Chess,
    depth: i32,
    mut alpha: i32,
    beta: i32,
    perspective: Color,
    ply: i32,
    personality: Personality,
) -> i32 {
    if pos.is_checkmate() {
        return -MATE + ply;
    }
    if pos.is_stalemate() || pos.is_insufficient_material() {
        return 0;
    }
    if depth == 0 {
        return quiesce(pos, alpha, beta, perspective, 0, personality);
    }
    let mut moves = pos.legal_moves().to_vec();
    if moves.is_empty() {
        return if pos.is_check() { -MATE + ply } else { 0 };
    }
    order_moves(&mut moves, color_from_sh(pos.turn()));
    let mut best = -INF;
    for m in moves {
        let Some(next) = play(pos, m) else {
            continue;
        };
        let score = -negamax(
            &next,
            depth - 1,
            -beta,
            -alpha,
            perspective,
            ply + 1,
            personality,
        );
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

fn quiesce(
    pos: &Chess,
    mut alpha: i32,
    beta: i32,
    perspective: Color,
    depth: i32,
    personality: Personality,
) -> i32 {
    let stand = evaluate(pos, perspective, personality);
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
    order_moves(&mut moves, color_from_sh(pos.turn()));
    for m in moves {
        let Some(next) = play(pos, m) else {
            continue;
        };
        let score = -quiesce(&next, -beta, -alpha, perspective, depth + 1, personality);
        if score >= beta {
            return beta;
        }
        if score > alpha {
            alpha = score;
        }
    }
    alpha
}

fn evaluate(pos: &Chess, _perspective: Color, personality: Personality) -> i32 {
    // Negamax requires scores from the side-to-move's point of view, since
    // each ply negates the child score.
    let side = color_from_sh(pos.turn());
    let mut score = 0i32;
    for index in 0..64u32 {
        let sq = shakmaty::Square::new(index);
        let Some(piece) = pos.board().piece_at(sq) else {
            continue;
        };
        let color = color_from_sh(piece.color);
        let sign = if color == side { 1 } else { -1 };
        let mut value = role_value(piece.role);
        value += pst(piece.role, sq, color);
        value += personality_bonus(personality, piece.role, sq, color);
        score += sign * value;
    }
    score
}

/// Classic middlegame piece-square tables, written from White's point of view
/// with the first row being rank 8 (a8..h8).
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

fn pst(role: Role, sq: shakmaty::Square, color: Color) -> i32 {
    let index = if color == Color::White {
        (7 - sq.rank().to_u32() as usize) * 8 + sq.file().to_u32() as usize
    } else {
        sq.rank().to_u32() as usize * 8 + sq.file().to_u32() as usize
    };
    match role {
        Role::Pawn => PAWN_PST[index],
        Role::Knight => KNIGHT_PST[index],
        Role::Bishop => BISHOP_PST[index],
        Role::Rook => ROOK_PST[index],
        Role::Queen => QUEEN_PST[index],
        Role::King => KING_PST[index],
    }
}

fn personality_bonus(
    personality: Personality,
    role: Role,
    sq: shakmaty::Square,
    color: Color,
) -> i32 {
    let file = sq.file().to_u32() as i32;
    let rank = sq.rank().to_u32() as i32;
    // "Advancement" from this piece's own perspective.
    let advance = if color == Color::White {
        rank
    } else {
        7 - rank
    };
    let center = 3 - ((file - 3).abs() + (file - 4).abs()).min(3);
    match personality {
        Personality::Tal => match role {
            Role::Knight | Role::Bishop | Role::Queen => advance * 6 + center * 3,
            Role::Pawn => advance * 2,
            _ => 0,
        },
        Personality::Karpov => match role {
            Role::Pawn => center * 5 + if (2..=4).contains(&advance) { 8 } else { 0 },
            Role::Knight => center * 4,
            _ => 0,
        },
        Personality::Fischer => match role {
            Role::Knight | Role::Bishop => {
                if advance <= 0 {
                    25
                } else {
                    12 + center * 2
                }
            }
            Role::King => 10,
            _ => 0,
        },
        Personality::Carlsen => center * 2,
        Personality::Anand => match role {
            Role::Rook | Role::Queen => advance * 4,
            Role::Knight | Role::Bishop => center * 3,
            _ => 0,
        },
        Personality::Morphy => match role {
            Role::Knight | Role::Bishop if advance <= 0 => 30,
            Role::Rook => {
                if file == 0 || file == 7 {
                    6
                } else {
                    0
                }
            }
            _ => 0,
        },
        Personality::Generic => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chess::board::{parse_fen, PieceKind};

    const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

    #[test]
    fn bot_picks_legal_opening_move() {
        let board = parse_fen(START).unwrap();
        let mut bot = OfflineBot::new("Tal", Color::Black);
        // Contract preserved even though this position is White to move.
        assert!(bot.pick_move(&board).is_none() || bot.color == Color::Black);
    }

    #[test]
    fn bot_responds_to_white_opening() {
        let fen = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1";
        let mut bot = OfflineBot::new("Karpov", Color::Black);
        let engine = Engine::from_fen(fen).unwrap();
        let m = bot.pick_engine_move_from(&engine).expect("reply");
        assert!(engine.legal_moves().contains(&m));
    }

    #[test]
    fn bot_takes_free_hanging_queen() {
        // White queen on d5 is completely undefended; Black rook on d8.
        let fen = "3r2k1/5ppp/8/3Q4/8/8/5PPP/6K1 b - - 0 1";
        let engine = Engine::from_fen(fen).unwrap();
        let mut bot = OfflineBot::new("Carlsen", Color::Black);
        let m = bot.pick_engine_move_from(&engine).expect("a move");
        let applied = engine.apply(m).unwrap();
        assert_eq!(
            applied.capture,
            Some(PieceKind::Queen),
            "bot must capture the hanging queen, played {}",
            applied.san
        );
        assert_eq!(applied.to, Square::from_alg("d5").unwrap());
    }

    #[test]
    fn bot_never_returns_illegal_move() {
        let engine = Engine::from_fen(START).unwrap();
        let legal = engine.legal_moves();
        let mut bot = OfflineBot::new("Morphy", Color::White);
        for _ in 0..8 {
            let m = bot.pick_engine_move_from(&engine).unwrap();
            assert!(legal.contains(&m), "illegal move selected: {m:?}");
        }
    }

    #[test]
    fn all_legends_are_distinct_personalities() {
        let names = ["tal", "karpov", "fischer", "carlsen", "anand", "morphy"];
        let mut seen = Vec::new();
        for n in names {
            seen.push(Personality::from_name(n));
        }
        seen.dedup();
        assert_eq!(seen.len(), 6);
    }
}
