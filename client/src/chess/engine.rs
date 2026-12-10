//! Authoritative local chess engine wrapper around [`shakmaty`].
//!
//! The UI still keeps its lightweight [`crate::chess::board::Board`] for FEN
//! parsing and theming, but every legality decision, SAN string, and terminal
//! game state is delegated to `shakmaty` here. This gives us castling,
//! en-passant, under-promotion, checks, checkmate, stalemate, and
//! insufficient-material detection for free — with no hand-rolled move
//! generation drift.
//!
//! Pure logic: no IO, no network, no clock reads.

use shakmaty::fen::Fen;
use shakmaty::san::SanPlus;
use shakmaty::{CastlingMode, Chess, EnPassantMode, Move, Position, Role};

use crate::chess::board::{Color, PieceKind, Square};

/// Convert a UI square (0 = a1) to a shakmaty square.
pub fn to_sh(sq: Square) -> shakmaty::Square {
    shakmaty::Square::new(sq.0 as u32)
}

/// Convert a shakmaty square to a UI square.
pub fn from_sh(sq: shakmaty::Square) -> Square {
    Square(sq.to_u32() as u8)
}

/// Convert UI color to shakmaty color.
pub fn color_to_sh(color: Color) -> shakmaty::Color {
    match color {
        Color::White => shakmaty::Color::White,
        Color::Black => shakmaty::Color::Black,
    }
}

/// Convert shakmaty color to UI color.
pub fn color_from_sh(color: shakmaty::Color) -> Color {
    match color {
        shakmaty::Color::White => Color::White,
        shakmaty::Color::Black => Color::Black,
    }
}

/// Convert a shakmaty role to a UI piece kind.
pub fn kind_from_role(role: Role) -> PieceKind {
    match role {
        Role::Pawn => PieceKind::Pawn,
        Role::Knight => PieceKind::Knight,
        Role::Bishop => PieceKind::Bishop,
        Role::Rook => PieceKind::Rook,
        Role::Queen => PieceKind::Queen,
        Role::King => PieceKind::King,
    }
}

/// Convert a UI piece kind to a shakmaty role.
pub fn role_from_kind(kind: PieceKind) -> Role {
    match kind {
        PieceKind::Pawn => Role::Pawn,
        PieceKind::Knight => Role::Knight,
        PieceKind::Bishop => Role::Bishop,
        PieceKind::Rook => Role::Rook,
        PieceKind::Queen => Role::Queen,
        PieceKind::King => Role::King,
    }
}

/// The result of applying one legal move to an [`Engine`].
#[derive(Debug, Clone)]
pub struct AppliedMove {
    /// The resulting position.
    pub next: Chess,
    /// Standard Algebraic Notation, including `+` / `#` when appropriate.
    pub san: String,
    /// Captured piece kind, if the move captured.
    pub capture: Option<PieceKind>,
    /// Promotion piece kind, if the move promotes.
    pub promotion: Option<PieceKind>,
    /// Origin square (king origin for castling).
    pub from: Square,
    /// Destination square (king destination for castling).
    pub to: Square,
    /// For castling moves: `(rook_from, rook_to)`.
    pub castle: Option<(Square, Square)>,
    /// Whether the side to move after the move is in check.
    pub check: bool,
    /// Whether the position is checkmate.
    pub checkmate: bool,
    /// Whether the position is stalemate.
    pub stalemate: bool,
    /// Whether the position has insufficient mating material.
    pub insufficient_material: bool,
}

/// A thin, cloneable wrapper over a shakmaty position.
#[derive(Debug, Clone)]
pub struct Engine {
    pub pos: Chess,
}

impl Engine {
    /// Start position.
    pub fn new() -> Self {
        Self { pos: Chess::new() }
    }

    /// Parse a full FEN string. Returns `None` on malformed input.
    pub fn from_fen(fen: &str) -> Option<Self> {
        let parsed: Fen = fen.parse().ok()?;
        let pos: Chess = parsed.into_position(CastlingMode::Standard).ok()?;
        Some(Self { pos })
    }

    /// Parse a FEN, falling back to the standard start position.
    pub fn from_fen_or_start(fen: &str) -> Self {
        Self::from_fen(fen).unwrap_or_default()
    }

    /// Side to move.
    pub fn turn(&self) -> Color {
        color_from_sh(self.pos.turn())
    }

    /// Full FEN of the current position.
    pub fn fen(&self) -> String {
        let setup = self.pos.to_setup(EnPassantMode::Legal);
        Fen::try_from_setup(setup)
            .map(|f| f.to_string())
            .unwrap_or_else(|e| e.ignore().to_string())
    }

    /// All legal moves.
    pub fn legal_moves(&self) -> Vec<Move> {
        self.pos.legal_moves().to_vec()
    }

    /// Unique legal destination squares for a piece on `from`.
    ///
    /// Castling reports the king's destination square (not the rook square),
    /// matching how the UI draws the move.
    pub fn legal_targets(&self, from: Square) -> Vec<Square> {
        let origin = to_sh(from);
        let mut targets: Vec<Square> = self
            .legal_moves()
            .into_iter()
            .filter(|m| m.from() == Some(origin))
            .map(|m| match m {
                Move::Castle { king, rook } => from_sh(castle_king_to(king, rook)),
                _ => from_sh(m.to()),
            })
            .collect();
        targets.sort_by_key(|s| s.0);
        targets.dedup();
        targets
    }

    /// Find the legal move matching `from`/`to`. Promotions default to queen
    /// when `promotion` is not supplied.
    pub fn find_move(
        &self,
        from: Square,
        to: Square,
        promotion: Option<PieceKind>,
    ) -> Option<Move> {
        let from_sh = to_sh(from);
        let to_sh = to_sh(to);
        let candidates: Vec<Move> = self
            .legal_moves()
            .into_iter()
            .filter(|m| m.from() == Some(from_sh))
            .filter(|m| match m {
                Move::Castle { king, rook } => {
                    let king_to = castle_king_to(*king, *rook);
                    king_to == to_sh
                }
                _ => m.to() == to_sh,
            })
            .collect();
        if candidates.is_empty() {
            return None;
        }
        if let Some(kind) = promotion {
            let wanted = role_from_kind(kind);
            if let Some(m) = candidates.iter().find(|m| m.promotion() == Some(wanted)) {
                return Some(*m);
            }
            // Requested promotion is not available; fall through to any
            // promotion (queen first) rather than making no move at all.
            if let Some(m) = candidates
                .iter()
                .find(|m| m.promotion() == Some(Role::Queen))
            {
                return Some(*m);
            }
        }
        // Prefer knight under-promotion only if explicitly requested above;
        // otherwise queen promotion first.
        candidates
            .iter()
            .find(|m| m.promotion() == Some(Role::Queen))
            .copied()
            .or_else(|| candidates.first().copied())
    }

    /// Format a legal move as SAN, including `+` / `#`.
    pub fn san(&self, m: Move) -> String {
        SanPlus::from_move(self.pos.clone(), m).to_string()
    }

    /// Apply a legal move, returning the resulting position and metadata.
    pub fn apply(&self, m: Move) -> Option<AppliedMove> {
        let san = SanPlus::from_move(self.pos.clone(), m).to_string();
        let capture = m.capture().map(kind_from_role);
        let promotion = m.promotion().map(kind_from_role);
        let (from, to, castle) = match m {
            Move::Castle { king, rook } => {
                let king_to = castle_king_to(king, rook);
                let kingside = rook > king;
                let rank = king.rank().to_u32() as u8;
                let rook_to_file: u8 = if kingside { 5 } else { 3 };
                let rook_to = Square(rank * 8 + rook_to_file);
                (
                    from_sh(king),
                    from_sh(king_to),
                    Some((from_sh(rook), rook_to)),
                )
            }
            _ => (
                m.from().map(from_sh).unwrap_or(Square(0)),
                from_sh(m.to()),
                None,
            ),
        };
        let next = self.pos.clone().play(m).ok()?;
        let check = next.is_check();
        let checkmate = next.is_checkmate();
        let stalemate = next.is_stalemate();
        let insufficient_material = next.is_insufficient_material();
        Some(AppliedMove {
            next,
            san,
            capture,
            promotion,
            from,
            to,
            castle,
            check,
            checkmate,
            stalemate,
            insufficient_material,
        })
    }

    /// Material balance in centipawn units (positive = White ahead).
    pub fn material_balance(&self) -> i32 {
        let mut score = 0i32;
        for sq in 0..64u32 {
            let sq = shakmaty::Square::new(sq);
            if let Some(piece) = self.pos.board().piece_at(sq) {
                let value = match piece.role {
                    Role::Pawn => 100,
                    Role::Knight => 320,
                    Role::Bishop => 330,
                    Role::Rook => 500,
                    Role::Queen => 900,
                    Role::King => 0,
                };
                match piece.color {
                    shakmaty::Color::White => score += value,
                    shakmaty::Color::Black => score -= value,
                }
            }
        }
        score
    }

    /// Current king square for `color`.
    pub fn king_square(&self, color: Color) -> Option<Square> {
        let king = self.pos.board().king_of(color_to_sh(color))?;
        Some(from_sh(king))
    }

    /// Piece at a UI square, if any.
    pub fn piece_at(&self, sq: Square) -> Option<(Color, PieceKind)> {
        let piece = self.pos.board().piece_at(to_sh(sq))?;
        Some((color_from_sh(piece.color), kind_from_role(piece.role)))
    }

    /// Is the side to move in check?
    pub fn in_check(&self) -> bool {
        self.pos.is_check()
    }

    /// Count how many legal moves by `color` target `sq` (square control).
    pub fn control_count(&self, sq: Square, color: Color) -> u32 {
        let mut count: u32 = 0;
        for mv in self.legal_moves() {
            let Some(from) = mv.from() else {
                continue;
            };
            if mv.to() != to_sh(sq) {
                continue;
            }
            let Some(piece) = self.pos.board().piece_at(from) else {
                continue;
            };
            if piece.color == color_to_sh(color) {
                count += 1;
            }
        }
        count
    }

    /// Is there any legal move?
    pub fn has_legal_moves(&self) -> bool {
        !self.pos.legal_moves().is_empty()
    }

    /// Current move number as used for SAN pair numbering (starts at 1).
    pub fn fullmoves(&self) -> u32 {
        u32::from(self.pos.fullmoves())
    }

    /// Half-move clock: plies since the last pawn move or capture.
    pub fn halfmoves(&self) -> u32 {
        self.pos.halfmoves()
    }

    /// Decompose a `Move` into UI squares plus promotion kind.
    ///
    /// Castling reports the king's origin/destination squares, matching how
    /// the UI draws the move.
    pub fn move_parts(m: Move) -> (Square, Square, Option<PieceKind>) {
        use crate::chess::engine::{from_sh, kind_from_role};
        match m {
            Move::Castle { king, rook } => {
                let rank = king.rank().to_u32() as u8;
                let king_to_file = if rook > king { 6 } else { 2 };
                (from_sh(king), Square(rank * 8 + king_to_file), None)
            }
            _ => {
                let promotion = m.promotion().map(kind_from_role);
                (
                    from_sh(m.from().expect("move has an origin")),
                    from_sh(m.to()),
                    promotion,
                )
            }
        }
    }

    /// Evaluation in centipawns from the side-to-move's point of view
    /// (positive = side to move ahead): material plus compact piece-square
    /// tables (center pawns, developed knights/bishops, castled king safety).
    pub fn eval_cp(&self) -> i32 {
        let side = self.turn();
        let mut score = self.material_balance();
        for sq in 0..64u32 {
            let sq = shakmaty::Square::new(sq);
            let Some(piece) = self.pos.board().piece_at(sq) else {
                continue;
            };
            let sign = if color_from_sh(piece.color) == side {
                1
            } else {
                -1
            };
            score += sign * pst(piece.role, sq, color_from_sh(piece.color));
        }
        match side {
            Color::White => score,
            Color::Black => -score,
        }
    }
}

/// Compact piece-square tables from White's point of view (rank 8 first).
const PAWN_PST: [i32; 64] = [
    0, 0, 0, 0, 0, 0, 0, 0, //
    5, 5, 5, 5, 5, 5, 5, 5, //
    0, 0, 0, 0, 0, 0, 0, 0, //
    0, 0, 0, 0, 0, 0, 0, 0, //
    0, 0, 0, 0, 0, 0, 0, 0, //
    0, 0, 0, 0, 0, 0, 0, 0, //
    0, 0, 0, 0, 0, 0, 0, 0, //
    0, 0, 0, 0, 0, 0, 0, 0,
];

const KNIGHT_PST: [i32; 64] = [
    -10, -10, -10, -10, -10, -10, -10, -10, //
    -10, 0, 0, 0, 0, 0, 0, -10, //
    -10, 0, 5, 5, 5, 5, 0, -10, //
    -10, 0, 5, 10, 10, 5, 0, -10, //
    -10, 0, 5, 10, 10, 5, 0, -10, //
    -10, 0, 5, 5, 5, 5, 0, -10, //
    -10, 0, 0, 0, 0, 0, 0, -10, //
    -10, -10, -10, -10, -10, -10, -10, -10,
];

const BISHOP_PST: [i32; 64] = [
    -10, -10, -10, -10, -10, -10, -10, -10, //
    -10, 0, 0, 0, 0, 0, 0, -10, //
    -10, 0, 5, 10, 10, 5, 0, -10, //
    -10, 5, 5, 10, 10, 5, 5, -10, //
    -10, 0, 10, 10, 10, 10, 0, -10, //
    -10, 10, 10, 10, 10, 10, 10, -10, //
    -10, 5, 0, 0, 0, 0, 5, -10, //
    -10, -10, -10, -10, -10, -10, -10, -10,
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
    // Mirror Black's squares so the table is always read from White's POV.
    let index = if color == Color::White {
        (7 - sq.rank().to_u32() as usize) * 8 + sq.file().to_u32() as usize
    } else {
        sq.rank().to_u32() as usize * 8 + sq.file().to_u32() as usize
    };
    match role {
        Role::Pawn => PAWN_PST[index],
        Role::Knight => KNIGHT_PST[index],
        Role::Bishop => BISHOP_PST[index],
        Role::Rook => 0,
        Role::Queen => 0,
        Role::King => KING_PST[index],
    }
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

fn castle_king_to(king: shakmaty::Square, rook: shakmaty::Square) -> shakmaty::Square {
    let rank = king.rank().to_u32() as u8;
    let file: u8 = if rook > king { 6 } else { 2 };
    shakmaty::Square::new((rank * 8 + file) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

    #[test]
    fn start_position_has_twenty_legal_moves() {
        let engine = Engine::from_fen(START).unwrap();
        assert_eq!(engine.legal_moves().len(), 20);
        assert!(!engine.in_check());
    }

    #[test]
    fn e4_is_san_e4_and_flips_turn() {
        let engine = Engine::from_fen(START).unwrap();
        let m = engine
            .find_move(
                Square::from_alg("e2").unwrap(),
                Square::from_alg("e4").unwrap(),
                None,
            )
            .unwrap();
        let applied = engine.apply(m).unwrap();
        assert_eq!(applied.san, "e4");
        assert_eq!(color_from_sh(applied.next.turn()), Color::Black);
    }

    #[test]
    fn castling_is_san_o_o() {
        let fen = "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1";
        let engine = Engine::from_fen(fen).unwrap();
        let m = engine
            .find_move(
                Square::from_alg("e1").unwrap(),
                Square::from_alg("g1").unwrap(),
                None,
            )
            .unwrap();
        let applied = engine.apply(m).unwrap();
        assert_eq!(applied.san, "O-O");
        assert!(applied.castle.is_some());
    }

    #[test]
    fn promotion_is_san_with_piece() {
        let fen = "8/P7/8/8/8/8/6k1/4K3 w - - 0 1";
        let engine = Engine::from_fen(fen).unwrap();
        let m = engine
            .find_move(
                Square::from_alg("a7").unwrap(),
                Square::from_alg("a8").unwrap(),
                Some(PieceKind::Queen),
            )
            .unwrap();
        let applied = engine.apply(m).unwrap();
        assert_eq!(applied.san, "a8=Q+");
        assert_eq!(applied.promotion, Some(PieceKind::Queen));
    }

    #[test]
    fn promotion_knight_rook_bishop() {
        let fen = "8/P7/8/8/8/8/6k1/4K3 w - - 0 1";
        for (promo, san) in [
            (PieceKind::Knight, "a8=N"),
            (PieceKind::Rook, "a8=R"),
            (PieceKind::Bishop, "a8=B+"),
        ] {
            let engine = Engine::from_fen(fen).unwrap();
            let m = engine
                .find_move(
                    Square::from_alg("a7").unwrap(),
                    Square::from_alg("a8").unwrap(),
                    Some(promo),
                )
                .unwrap_or_else(|| panic!("no {promo:?} promotion"));
            let applied = engine.apply(m).unwrap();
            assert_eq!(applied.san, san, "{promo:?} promotion san");
            assert_eq!(applied.promotion, Some(promo), "{promo:?} promotion kind");
        }
    }

    #[test]
    fn scholar_mate_is_checkmate() {
        let fen = "r1bqkb1r/pppp1Qpp/2n2n2/4p3/2B1P3/8/PPPP1PPP/RNB1K1NR b KQkq - 0 4";
        let engine = Engine::from_fen(fen).unwrap();
        assert!(engine.pos.is_checkmate());
    }

    #[test]
    fn fen_round_trips() {
        let engine = Engine::from_fen(START).unwrap();
        assert_eq!(engine.fen(), START);
    }
}
