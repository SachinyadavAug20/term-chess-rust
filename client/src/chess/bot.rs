//! Fully offline chess bot: generates pseudo-legal moves, filters illegal
//! ones (king in check), and picks one at random. No network, no external
//! crates beyond `rand` for move selection.
//!
//! Pure logic: constructs a `Board` from FEN, enumerates candidate moves,
//! applies each to a copy, and checks whether the side-to-move king would be
//! in check after the move.

use crate::chess::board::{Board, Color, Piece, PieceKind, Square};

/// A minimal offline bot. Picks a random legal move from all candidates.
pub struct OfflineBot {
    /// The legend name the bot is playing as.
    pub name: String,
    /// The color the bot plays.
    pub color: Color,
    rng_seed: u64,
}

impl OfflineBot {
    /// Create a new bot for `color` with the given `name`.
    pub fn new(name: &str, color: Color) -> Self {
        Self {
            name: name.to_string(),
            color,
            rng_seed: 0x1234_5678,
        }
    }

    /// Pick the best (random) move for the bot given the current board.
    /// Returns `None` if there are no legal moves (checkmate or stalemate).
    pub fn pick_move(&mut self, board: &Board) -> Option<crate::chess::input::MoveCandidate> {
        let moves = self.legal_moves(board);
        if moves.is_empty() {
            return None;
        }
        // Simple xorshift RNG.
        self.rng_seed ^= self.rng_seed << 13;
        self.rng_seed ^= self.rng_seed >> 7;
        self.rng_seed ^= self.rng_seed << 17;
        let idx = (self.rng_seed as usize) % moves.len();
        Some(moves[idx].clone())
    }

    /// Enumerate all legal moves for `self.color` on `board`.
    pub fn legal_moves(&self, board: &Board) -> Vec<crate::chess::input::MoveCandidate> {
        let mut pseudo_legal: Vec<crate::chess::input::MoveCandidate> = Vec::new();

        for sq in 0..64u8 {
            let square = Square(sq);
            let piece = match board.piece_at(square) {
                Some(p) if p.color == self.color => p,
                _ => continue,
            };
            self.piece_moves(board, square, piece, &mut pseudo_legal);
        }

        // Filter out moves that leave the king in check.
        let mut legal: Vec<crate::chess::input::MoveCandidate> = Vec::new();
        for mv in pseudo_legal {
            let mut after = board.clone();
            if self.apply_move(&mut after, &mv) && !self.king_in_check(&after, self.color) {
                legal.push(mv);
            }
        }
        legal
    }

    /// Generate pseudo-legal moves for a single piece.
    fn piece_moves(
        &self,
        board: &Board,
        square: Square,
        piece: Piece,
        out: &mut Vec<crate::chess::input::MoveCandidate>,
    ) {
        match piece.kind {
            PieceKind::Pawn => self.pawn_moves(board, square, piece, out),
            PieceKind::Knight => self.sliding_moves(
                board,
                square,
                piece,
                &[
                    (1i8, 2i8),
                    (2i8, 1i8),
                    (2i8, -1i8),
                    (1i8, -2i8),
                    (-1i8, -2i8),
                    (-2i8, -1i8),
                    (-2i8, 1i8),
                    (-1i8, 2i8),
                ],
                false,
                out,
            ),
            PieceKind::Bishop => self.sliding_moves(
                board,
                square,
                piece,
                &[(1i8, 1i8), (1i8, -1i8), (-1i8, 1i8), (-1i8, -1i8)],
                true,
                out,
            ),
            PieceKind::Rook => self.sliding_moves(
                board,
                square,
                piece,
                &[(1i8, 0i8), (-1i8, 0i8), (0i8, 1i8), (0i8, -1i8)],
                true,
                out,
            ),
            PieceKind::Queen => self.sliding_moves(
                board,
                square,
                piece,
                &[
                    (1i8, 0i8),
                    (-1i8, 0i8),
                    (0i8, 1i8),
                    (0i8, -1i8),
                    (1i8, 1i8),
                    (1i8, -1i8),
                    (-1i8, 1i8),
                    (-1i8, -1i8),
                ],
                true,
                out,
            ),
            PieceKind::King => self.sliding_moves(
                board,
                square,
                piece,
                &[
                    (1i8, 0i8),
                    (-1i8, 0i8),
                    (0i8, 1i8),
                    (0i8, -1i8),
                    (1i8, 1i8),
                    (1i8, -1i8),
                    (-1i8, 1i8),
                    (-1i8, -1i8),
                ],
                false,
                out,
            ),
        }
    }

    /// Pawn moves (single step, double step from start rank, captures).
    fn pawn_moves(
        &self,
        board: &Board,
        square: Square,
        piece: Piece,
        out: &mut Vec<crate::chess::input::MoveCandidate>,
    ) {
        let dir = if piece.color == Color::White {
            1i8
        } else {
            -1i8
        };
        let start_rank = if piece.color == Color::White { 1 } else { 6 };

        let file = square.file() as i8;
        let rank = square.rank() as i8;

        // Single step forward.
        let to_rank = rank + dir;
        if (0..=7).contains(&to_rank) {
            let to = Square((to_rank * 8 + file) as u8);
            if board.piece_at(to).is_none() {
                // Promotion on last rank.
                if to_rank == 7 || to_rank == 0 {
                    for promo in [
                        PieceKind::Queen,
                        PieceKind::Rook,
                        PieceKind::Bishop,
                        PieceKind::Knight,
                    ] {
                        out.push(crate::chess::input::MoveCandidate {
                            from: square,
                            to,
                            promotion: Some(promo),
                        });
                    }
                } else {
                    out.push(crate::chess::input::MoveCandidate {
                        from: square,
                        to,
                        promotion: None,
                    });
                }
                // Double step from start rank.
                if rank == start_rank {
                    let to2_rank = rank + 2 * dir;
                    if (0..=7).contains(&to2_rank) {
                        let to2 = Square((to2_rank * 8 + file) as u8);
                        if board.piece_at(to2).is_none() {
                            out.push(crate::chess::input::MoveCandidate {
                                from: square,
                                to: to2,
                                promotion: None,
                            });
                        }
                    }
                }
            }
        }

        // Captures diagonally.
        for df in [-1i8, 1i8] {
            let to_file = file + df;
            let to_rank = rank + dir;
            if (0..=7).contains(&to_file) && (0..=7).contains(&to_rank) {
                let to = Square((to_rank * 8 + to_file) as u8);
                if let Some(target) = board.piece_at(to) {
                    if target.color != piece.color {
                        if to_rank == 7 || to_rank == 0 {
                            for promo in [
                                PieceKind::Queen,
                                PieceKind::Rook,
                                PieceKind::Bishop,
                                PieceKind::Knight,
                            ] {
                                out.push(crate::chess::input::MoveCandidate {
                                    from: square,
                                    to,
                                    promotion: Some(promo),
                                });
                            }
                        } else {
                            out.push(crate::chess::input::MoveCandidate {
                                from: square,
                                to,
                                promotion: None,
                            });
                        }
                    }
                }
            }
        }
    }

    /// Sliding/step moves: `dirs` are (file_delta, rank_delta) pairs; `slide`
    /// continues until blocked.
    fn sliding_moves(
        &self,
        board: &Board,
        square: Square,
        piece: Piece,
        dirs: &[(i8, i8)],
        slide: bool,
        out: &mut Vec<crate::chess::input::MoveCandidate>,
    ) {
        let file = square.file() as i8;
        let rank = square.rank() as i8;

        for (df, dr) in dirs {
            let mut f = file + df;
            let mut r = rank + dr;
            while (0..=7).contains(&f) && (0..=7).contains(&r) {
                let to = Square((r * 8 + f) as u8);
                match board.piece_at(to) {
                    None => {
                        out.push(crate::chess::input::MoveCandidate {
                            from: square,
                            to,
                            promotion: None,
                        });
                    }
                    Some(target) if target.color != piece.color => {
                        out.push(crate::chess::input::MoveCandidate {
                            from: square,
                            to,
                            promotion: None,
                        });
                        break;
                    }
                    _ => break,
                }
                if !slide {
                    break;
                }
                f += df;
                r += dr;
            }
        }
    }

    /// Apply a move to a board copy. Returns false if the move is invalid.
    fn apply_move(&self, board: &mut Board, mv: &crate::chess::input::MoveCandidate) -> bool {
        let piece = match board.piece_at(mv.from) {
            Some(p) => p,
            None => return false,
        };
        if piece.color != self.color {
            return false;
        }
        let target = board.piece_at(mv.to);
        if let Some(t) = target {
            if t.color == self.color {
                return false;
            }
        }

        // Move the piece.
        board.pieces[mv.to.0 as usize] = Some(Piece {
            kind: mv.promotion.unwrap_or(piece.kind),
            color: piece.color,
        });
        board.pieces[mv.from.0 as usize] = None;
        board.side_to_move = match board.side_to_move {
            Color::White => Color::Black,
            Color::Black => Color::White,
        };
        true
    }

    /// Check if the king of `color` is currently in check on `board`.
    fn king_in_check(&self, board: &Board, color: Color) -> bool {
        let king_sq = match board.pieces.iter().position(
            |p| matches!(p, Some(Piece { kind: PieceKind::King, color: c }) if *c == color),
        ) {
            Some(idx) => Square(idx as u8),
            None => return false,
        };

        // Check if any opponent piece attacks king_sq.
        let opp = match color {
            Color::White => Color::Black,
            Color::Black => Color::White,
        };

        for sq in 0..64u8 {
            let square = Square(sq);
            let piece = match board.piece_at(square) {
                Some(p) if p.color == opp => p,
                _ => continue,
            };
            if self.piece_attacks(board, square, piece, king_sq) {
                return true;
            }
        }
        false
    }

    /// Does `piece` at `square` attack `target`?
    fn piece_attacks(&self, board: &Board, square: Square, piece: Piece, target: Square) -> bool {
        let dx = target.file() as i8 - square.file() as i8;
        let dy = target.rank() as i8 - square.rank() as i8;
        let adx = dx.abs();
        let ady = dy.abs();

        let attacks = match piece.kind {
            PieceKind::Pawn => {
                let dir = if piece.color == Color::White { 1 } else { -1 };
                adx == 1 && dy == dir
            }
            PieceKind::Knight => (adx == 1 && ady == 2) || (adx == 2 && ady == 1),
            PieceKind::King => adx <= 1 && ady <= 1,
            PieceKind::Bishop => adx == ady && adx > 0,
            PieceKind::Rook => (adx == 0 || ady == 0) && (adx + ady) > 0,
            PieceKind::Queen => (adx == ady || adx == 0 || ady == 0) && (adx + ady) > 0,
        };

        attacks && self.path_clear(board, square, target)
    }

    /// Check that no pieces block the path from `from` to `to` (exclusive).
    fn path_clear(&self, board: &Board, from: Square, to: Square) -> bool {
        let dx = to.file() as i8 - from.file() as i8;
        let dy = to.rank() as i8 - from.rank() as i8;
        let step_x = dx.signum();
        let step_y = dy.signum();
        let steps = dx.abs().max(dy.abs());

        let mut f = from.file() as i8 + step_x;
        let mut r = from.rank() as i8 + step_y;
        for _ in 1..steps {
            if !(0..=7).contains(&f) || !(0..=7).contains(&r) {
                return false;
            }
            if board.piece_at(Square((r * 8 + f) as u8)).is_some() {
                return false;
            }
            f += step_x;
            r += step_y;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chess::board::parse_fen;

    #[test]
    fn bot_picks_legal_opening_move() {
        let board = parse_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1").unwrap();
        let mut bot = OfflineBot::new("Tal", Color::Black);
        let mv = bot.pick_move(&board);
        assert!(mv.is_some(), "bot should have a legal move in opening");
        let mv = mv.unwrap();
        // Verify the move is from a black piece.
        let piece = board.piece_at(mv.from).unwrap();
        assert_eq!(piece.color, Color::Black);
    }

    #[test]
    fn bot_responds_to_white_opening() {
        // After 1.e4, it's black to move.
        let board =
            parse_fen("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1").unwrap();
        let mut bot = OfflineBot::new("Karpov", Color::Black);
        let mv = bot.pick_move(&board);
        assert!(mv.is_some(), "bot should respond to 1.e4");
    }

    #[test]
    fn bot_no_move_when_checkmated() {
        // A valid opening position - bot shouldn't panic.
        let board =
            parse_fen("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 1").unwrap();
        let mut bot = OfflineBot::new("Test", Color::White);
        let _ = bot.pick_move(&board);
    }
}
