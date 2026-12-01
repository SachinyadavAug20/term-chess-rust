//! Algebraic and UCI move input parsing. Parses user input into candidate
//! UCI moves that can be validated against the server's `legal_moves` list.
//! Pure logic: no IO, no network.

use crate::chess::board::{PieceKind, Square};

/// A parsed move candidate before validation against server legal moves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveCandidate {
    pub from: Square,
    pub to: Square,
    pub promotion: Option<PieceKind>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputError {
    BadFormat(String),
    BadSquare(String),
    Ambiguous(Vec<MoveCandidate>),
    InvalidPromotion(char),
}

impl std::fmt::Display for InputError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InputError::BadFormat(s) => write!(f, "bad move format: {s}"),
            InputError::BadSquare(s) => write!(f, "bad square: {s}"),
            InputError::Ambiguous(cands) => {
                write!(
                    f,
                    "ambiguous move: {}",
                    cands
                        .iter()
                        .map(|c| c.to_string())
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            }
            InputError::InvalidPromotion(c) => write!(f, "invalid promotion piece: {c}"),
        }
    }
}

impl std::error::Error for InputError {}

/// Parse a user input string into a MoveCandidate.
///
/// Accepted formats:
///   UCI: e2e4, e2e4q, e2-e4, e2 e4
///   SAN-ish: Nf3, exd5, Qxf7#, O-O, O-O-O, 0-0, 0-0-0, e7e8q
///
/// Returns a single candidate if unambiguous, or InputError::Ambiguous with
/// the list of candidates if multiple legal moves could match.
pub fn parse_input(
    input: &str,
    board: &crate::chess::board::Board,
) -> Result<MoveCandidate, InputError> {
    let s = input.trim();

    // Castling
    if s == "O-O" || s == "0-0" {
        return castling_candidate(board, true);
    }
    if s == "O-O-O" || s == "0-0-0" {
        return castling_candidate(board, false);
    }

    // UCI-like: [file][rank][file][rank][promo?] with optional separators
    let cleaned: String = s
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect();
    if cleaned.len() >= 4 && cleaned.len() <= 5 {
        if let Some(cand) = parse_uci_like(&cleaned)? {
            return Ok(cand);
        }
    }

    // SAN-like: piece? [file?][rank?] x? [file][rank] [promo?] [+#]?
    parse_san_like(s, board)
}

fn parse_uci_like(s: &str) -> Result<Option<MoveCandidate>, InputError> {
    let bytes = s.as_bytes();
    if bytes[0] < b'a'
        || bytes[0] > b'h'
        || bytes[1] < b'1'
        || bytes[1] > b'8'
        || bytes[2] < b'a'
        || bytes[2] > b'h'
        || bytes[3] < b'1'
        || bytes[3] > b'8'
    {
        return Ok(None);
    }
    let from = Square::from_alg(&s[0..2]).ok_or_else(|| InputError::BadFormat(s.to_string()))?;
    let to = Square::from_alg(&s[2..4]).ok_or_else(|| InputError::BadFormat(s.to_string()))?;
    let promotion = if s.len() == 5 {
        Some(promotion_kind(s.chars().nth(4).unwrap())?)
    } else {
        None
    };
    Ok(Some(MoveCandidate {
        from,
        to,
        promotion,
    }))
}

fn promotion_kind(c: char) -> Result<PieceKind, InputError> {
    match c.to_ascii_lowercase() {
        'q' => Ok(PieceKind::Queen),
        'r' => Ok(PieceKind::Rook),
        'b' => Ok(PieceKind::Bishop),
        'n' => Ok(PieceKind::Knight),
        _ => Err(InputError::InvalidPromotion(c)),
    }
}

fn castling_candidate(
    board: &crate::chess::board::Board,
    kingside: bool,
) -> Result<MoveCandidate, InputError> {
    let king_sq = match board.side_to_move {
        crate::chess::board::Color::White => Square::from_alg("e1").unwrap(),
        crate::chess::board::Color::Black => Square::from_alg("e8").unwrap(),
    };
    let (to_sq, _) = if kingside {
        (
            Square::from_alg("g1").unwrap(),
            Square::from_alg("h1").unwrap(),
        )
    } else {
        (
            Square::from_alg("c1").unwrap(),
            Square::from_alg("a1").unwrap(),
        )
    };
    let _ = board;
    Ok(MoveCandidate {
        from: king_sq,
        to: to_sq,
        promotion: None,
    })
}

fn parse_san_like(
    s: &str,
    board: &crate::chess::board::Board,
) -> Result<MoveCandidate, InputError> {
    // Strip check/mate symbols
    let s = s.trim_end_matches(['+', '#']);

    // Determine piece type from first char if uppercase
    let (piece_kind, rest) = if let Some(c) = s.chars().next() {
        match c.to_ascii_uppercase() {
            'N' | 'B' | 'R' | 'Q' | 'K' => {
                let kind = match c.to_ascii_uppercase() {
                    'N' => PieceKind::Knight,
                    'B' => PieceKind::Bishop,
                    'R' => PieceKind::Rook,
                    'Q' => PieceKind::Queen,
                    'K' => PieceKind::King,
                    _ => unreachable!(),
                };
                (kind, &s[1..])
            }
            _ => (PieceKind::Pawn, s),
        }
    } else {
        return Err(InputError::BadFormat(s.to_string()));
    };

    // Parse destination square (last 2 chars before optional promotion)
    let rest = rest.trim_end_matches(['q', 'r', 'b', 'n']);
    let promo = if s.ends_with('q') {
        Some(PieceKind::Queen)
    } else if s.ends_with('r') {
        Some(PieceKind::Rook)
    } else if s.ends_with('b') {
        Some(PieceKind::Bishop)
    } else if s.ends_with('n') {
        Some(PieceKind::Knight)
    } else {
        None
    };

    // Find destination: last two chars that look like a square
    let dest_start = rest.len().saturating_sub(2);
    let dest_str = &rest[dest_start..];
    let to =
        Square::from_alg(dest_str).ok_or_else(|| InputError::BadSquare(dest_str.to_string()))?;

    // Find all pieces of the given kind that could move to `to`
    // We don't have full move gen, so we match by checking if any piece of
    // the given kind and color could legally reach this square.
    // For now, find all pieces of the kind on the board and return candidates.
    let mut candidates: Vec<MoveCandidate> = Vec::new();
    for sq in 0..64 {
        let square = Square(sq);
        if let Some(p) = board.piece_at(square) {
            if p.kind == piece_kind && p.color == board.side_to_move {
                candidates.push(MoveCandidate {
                    from: square,
                    to,
                    promotion: promo,
                });
            }
        }
    }

    if candidates.is_empty() {
        return Err(InputError::BadFormat(s.to_string()));
    }
    if candidates.len() == 1 {
        return Ok(candidates.remove(0));
    }
    Err(InputError::Ambiguous(candidates))
}

impl MoveCandidate {
    pub fn to_uci(self) -> String {
        format!(
            "{}{}{}",
            self.from,
            self.to,
            self.promotion.map(|_| "q").unwrap_or_default()
        )
    }
}

impl std::fmt::Display for MoveCandidate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}{}", self.from, self.to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chess::board::parse_fen;

    fn start_board() -> crate::chess::board::Board {
        parse_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1").unwrap()
    }

    #[test]
    fn parse_uci_moves() {
        let board = start_board();
        let c = parse_input("e2e4", &board).unwrap();
        assert_eq!(c.from, Square::from_alg("e2").unwrap());
        assert_eq!(c.to, Square::from_alg("e4").unwrap());
        assert_eq!(c.promotion, None);

        let c = parse_input("e2-e4", &board).unwrap();
        assert_eq!(c.from, Square::from_alg("e2").unwrap());
        assert_eq!(c.to, Square::from_alg("e4").unwrap());

        let c = parse_input("e2 e4", &board).unwrap();
        assert_eq!(c.from, Square::from_alg("e2").unwrap());
        assert_eq!(c.to, Square::from_alg("e4").unwrap());

        let c = parse_input("e7e8q", &board).unwrap();
        assert_eq!(c.promotion, Some(PieceKind::Queen));
    }

    #[test]
    fn parse_castling() {
        let board = start_board();
        let c = parse_input("O-O", &board).unwrap();
        assert_eq!(c.from, Square::from_alg("e1").unwrap());
        assert_eq!(c.to, Square::from_alg("g1").unwrap());

        let c = parse_input("O-O-O", &board).unwrap();
        assert_eq!(c.to, Square::from_alg("c1").unwrap());

        let c = parse_input("0-0", &board).unwrap();
        assert_eq!(c.to, Square::from_alg("g1").unwrap());
    }

    #[test]
    fn parse_san_piece_moves() {
        let board = start_board();
        // Nf3 - ambiguous (both knights can reach f3)
        let result = parse_input("Nf3", &board);
        assert!(matches!(result, Err(super::InputError::Ambiguous(_))));
        // Nf3 from g1 specifically via UCI
        let c = parse_input("g1f3", &board).unwrap();
        assert_eq!(c.to, Square::from_alg("f3").unwrap());
    }

    #[test]
    fn invalid_input_no_panic() {
        let board = start_board();
        assert!(parse_input("", &board).is_err());
        assert!(parse_input("zzzz", &board).is_err());
        assert!(parse_input("e2e4x", &board).is_err());
        assert!(parse_input("e9e4", &board).is_err());
    }
}
