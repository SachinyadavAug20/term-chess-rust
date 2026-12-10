//! Chess board representation, FEN parsing, and square algebra conversion.
//! Pure logic: no IO, no network.

/// A square on the board, indexed 0..63 where 0 = a1, 7 = h1, 56 = a8, 63 = h8.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Square(pub u8);

impl Square {
    pub fn from_alg(alg: &str) -> Option<Self> {
        let bytes = alg.as_bytes();
        if bytes.len() != 2 {
            return None;
        }
        let file = bytes[0] as char;
        let rank = bytes[1] as char;
        if !('a'..='h').contains(&file) || !('1'..='8').contains(&rank) {
            return None;
        }
        let x = file as u8 - b'a';
        let y = rank as u8 - b'1';
        Some(Square(y * 8 + x))
    }

    pub fn to_alg(self) -> String {
        let x = self.0 % 8;
        let y = self.0 / 8;
        format!("{}{}", (b'a' + x) as char, (b'1' + y) as char)
    }

    pub fn file(self) -> u8 {
        self.0 % 8
    }

    pub fn rank(self) -> u8 {
        self.0 / 8
    }
}

impl std::fmt::Display for Square {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.to_alg())
    }
}

/// A chess piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Piece {
    pub kind: PieceKind,
    pub color: Color,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PieceKind {
    Pawn,
    Knight,
    Bishop,
    Rook,
    Queen,
    King,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Color {
    #[default]
    White,
    Black,
}

impl Piece {
    pub fn symbol(self) -> char {
        let base = match self.kind {
            PieceKind::Pawn => 'p',
            PieceKind::Knight => 'n',
            PieceKind::Bishop => 'b',
            PieceKind::Rook => 'r',
            PieceKind::Queen => 'q',
            PieceKind::King => 'k',
        };
        if self.color == Color::White {
            base.to_ascii_uppercase()
        } else {
            base
        }
    }
}

/// A chess board with piece placement and side to move.
#[derive(Debug, Clone)]
pub struct Board {
    pub pieces: [Option<Piece>; 64],
    pub side_to_move: Color,
    pub castling: CastlingRights,
    pub en_passant: Option<Square>,
    pub halfmove_clock: u32,
    pub fullmove_number: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CastlingRights {
    pub white_kingside: bool,
    pub white_queenside: bool,
    pub black_kingside: bool,
    pub black_queenside: bool,
}

impl Default for CastlingRights {
    fn default() -> Self {
        Self {
            white_kingside: true,
            white_queenside: true,
            black_kingside: true,
            black_queenside: true,
        }
    }
}

impl Default for Board {
    fn default() -> Self {
        Self {
            pieces: [None; 64],
            side_to_move: Color::White,
            castling: CastlingRights::default(),
            en_passant: None,
            halfmove_clock: 0,
            fullmove_number: 1,
        }
    }
}

impl Board {
    pub fn piece_at(&self, square: Square) -> Option<Piece> {
        self.pieces[square.0 as usize]
    }

    /// Render the board as a simple FEN string (piece placement + side to move).
    pub fn to_simple_fen(&self) -> String {
        let mut rows: Vec<String> = Vec::new();
        for rank in (0..8).rev() {
            let mut row = String::new();
            let mut empty = 0u8;
            for file in 0..8 {
                let sq = Square(rank * 8 + file);
                match self.piece_at(sq) {
                    None => empty += 1,
                    Some(p) => {
                        if empty > 0 {
                            row.push(char::from_digit(empty.into(), 10).unwrap());
                            empty = 0;
                        }
                        row.push(p.symbol());
                    }
                }
            }
            if empty > 0 {
                row.push(char::from_digit(empty.into(), 10).unwrap());
            }
            rows.push(row);
        }
        let side = match self.side_to_move {
            Color::White => "w",
            Color::Black => "b",
        };
        format!("{} {} - - 0 1", rows.join("/"), side)
    }

    /// Apply a move (from/to squares, optional promotion) and return a new Board
    /// with the move made and side to move flipped. Returns None if no piece
    /// exists at `from`.
    pub fn apply_move(
        &self,
        from: Square,
        to: Square,
        promotion: Option<PieceKind>,
    ) -> Option<Self> {
        let piece = self.piece_at(from)?;
        let mut next = self.clone();
        let kind = promotion.unwrap_or(piece.kind);
        next.pieces[to.0 as usize] = Some(Piece {
            kind,
            color: piece.color,
        });
        next.pieces[from.0 as usize] = None;
        next.side_to_move = match next.side_to_move {
            Color::White => Color::Black,
            Color::Black => Color::White,
        };
        Some(next)
    }
}

/// Parse a FEN string into a Board. Returns error on invalid FEN.
pub fn parse_fen(fen: &str) -> Result<Board, FenError> {
    let parts: Vec<&str> = fen.split_whitespace().collect();
    if parts.len() < 2 {
        return Err(FenError::TooFewFields);
    }

    let mut pieces = [None; 64];
    let mut square: i32 = 56; // start at rank 8 (index 56 = a8)

    for c in parts[0].chars() {
        match c {
            '1'..='8' => {
                let n = c.to_digit(10).unwrap() as i32;
                square += n;
            }
            '/' => {
                if square % 8 != 0 {
                    return Err(FenError::BadRank);
                }
                square -= 16; // move to start of next rank down
            }
            'P' => {
                pieces[square as usize] = Some(Piece {
                    kind: PieceKind::Pawn,
                    color: Color::White,
                });
                square += 1;
            }
            'N' => {
                pieces[square as usize] = Some(Piece {
                    kind: PieceKind::Knight,
                    color: Color::White,
                });
                square += 1;
            }
            'B' => {
                pieces[square as usize] = Some(Piece {
                    kind: PieceKind::Bishop,
                    color: Color::White,
                });
                square += 1;
            }
            'R' => {
                pieces[square as usize] = Some(Piece {
                    kind: PieceKind::Rook,
                    color: Color::White,
                });
                square += 1;
            }
            'Q' => {
                pieces[square as usize] = Some(Piece {
                    kind: PieceKind::Queen,
                    color: Color::White,
                });
                square += 1;
            }
            'K' => {
                pieces[square as usize] = Some(Piece {
                    kind: PieceKind::King,
                    color: Color::White,
                });
                square += 1;
            }
            'p' => {
                pieces[square as usize] = Some(Piece {
                    kind: PieceKind::Pawn,
                    color: Color::Black,
                });
                square += 1;
            }
            'n' => {
                pieces[square as usize] = Some(Piece {
                    kind: PieceKind::Knight,
                    color: Color::Black,
                });
                square += 1;
            }
            'b' => {
                pieces[square as usize] = Some(Piece {
                    kind: PieceKind::Bishop,
                    color: Color::Black,
                });
                square += 1;
            }
            'r' => {
                pieces[square as usize] = Some(Piece {
                    kind: PieceKind::Rook,
                    color: Color::Black,
                });
                square += 1;
            }
            'q' => {
                pieces[square as usize] = Some(Piece {
                    kind: PieceKind::Queen,
                    color: Color::Black,
                });
                square += 1;
            }
            'k' => {
                pieces[square as usize] = Some(Piece {
                    kind: PieceKind::King,
                    color: Color::Black,
                });
                square += 1;
            }
            _ => return Err(FenError::BadPiece(c)),
        }
    }

    let side_to_move = if parts.len() > 1 && parts[1] == "b" {
        Color::Black
    } else {
        Color::White
    };

    let mut castling = CastlingRights::default();
    if parts.len() > 2 {
        for c in parts[2].chars() {
            match c {
                'K' => castling.white_kingside = true,
                'Q' => castling.white_queenside = true,
                'k' => castling.black_kingside = true,
                'q' => castling.black_queenside = true,
                '-' => {}
                _ => return Err(FenError::BadCastling(c)),
            }
        }
    }

    let en_passant = if parts.len() > 3 && parts[3] != "-" {
        Some(Square::from_alg(parts[3]).ok_or(FenError::BadEnPassant)?)
    } else {
        None
    };

    let halfmove_clock = parts
        .get(4)
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0);
    let fullmove_number = parts
        .get(5)
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(1);

    Ok(Board {
        pieces,
        side_to_move,
        castling,
        en_passant,
        halfmove_clock,
        fullmove_number,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FenError {
    TooFewFields,
    BadRank,
    BadPiece(char),
    BadCastling(char),
    BadEnPassant,
}

impl std::fmt::Display for FenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FenError::TooFewFields => write!(f, "FEN has too few fields"),
            FenError::BadRank => write!(f, "FEN rank error"),
            FenError::BadPiece(c) => write!(f, "FEN bad piece: {c}"),
            FenError::BadCastling(c) => write!(f, "FEN bad castling: {c}"),
            FenError::BadEnPassant => write!(f, "FEN bad en passant"),
        }
    }
}

impl std::error::Error for FenError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn square_conversion_round_trip() {
        for sq in 0..64 {
            let s = Square(sq);
            let alg = s.to_alg();
            let back = Square::from_alg(&alg).unwrap();
            assert_eq!(s, back, "round trip failed for {sq}: {alg}");
        }
    }

    #[test]
    fn square_from_alg_invalid() {
        assert!(Square::from_alg("i9").is_none());
        assert!(Square::from_alg("a0").is_none());
        assert!(Square::from_alg("z1").is_none());
        assert!(Square::from_alg("a").is_none());
        assert!(Square::from_alg("").is_none());
    }

    #[test]
    fn parse_start_fen() {
        let fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
        let board = parse_fen(fen).unwrap();
        assert_eq!(board.side_to_move, Color::White);
        assert_eq!(
            board.piece_at(Square::from_alg("e1").unwrap()),
            Some(Piece {
                kind: PieceKind::King,
                color: Color::White
            })
        );
        assert_eq!(
            board.piece_at(Square::from_alg("e8").unwrap()),
            Some(Piece {
                kind: PieceKind::King,
                color: Color::Black
            })
        );
        assert_eq!(board.piece_at(Square::from_alg("a4").unwrap()), None);
    }

    #[test]
    fn parse_fen_invalid() {
        assert!(parse_fen("invalid").is_err());
    }

    #[test]
    fn fen_round_trip_64_squares() {
        let start = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
        let board = parse_fen(start).unwrap();
        for sq in 0..64 {
            let s = Square(sq);
            let alg = s.to_alg();
            let back = Square::from_alg(&alg).unwrap();
            assert_eq!(s, back, "square {sq} ({alg}) round-trip failed");
            let _ = board.piece_at(s);
        }
    }
}
