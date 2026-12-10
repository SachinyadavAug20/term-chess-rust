//! Direct SAN input: character validation and prefix/exact matching against
//! the legal move list.
//! Pure logic: no IO, no network.

use crate::chess::board::{PieceKind, Square};
use crate::chess::engine::Engine;

/// Valid characters for the direct SAN input buffer.
///
/// `x` is included here; the caller decides whether a bare `x` toggles
/// X-Ray instead (when the buffer is empty).
pub fn is_san_char(c: char) -> bool {
    matches!(
        c,
        'a'..='h' | '1'..='8' | 'N' | 'B' | 'R' | 'Q' | 'K' | 'O' | '-' | '=' | '+' | '#' | 'x'
    )
}

/// A legal move that matches a SAN input (prefix or exact).
#[derive(Debug, Clone)]
pub struct SanMatch {
    pub from: Square,
    pub to: Square,
    pub promotion: Option<PieceKind>,
    pub san: String,
}

/// Normalise a SAN string for comparison. Castling (`O-O`, `O-O-O`) is
/// matched case-insensitively; everything else is compared as typed.
fn san_key(san: &str) -> String {
    if san == "O-O" || san == "O-O-O" {
        san.to_ascii_uppercase()
    } else {
        san.to_string()
    }
}

/// All legal moves whose SAN starts with `san_input` (prefix match).
/// Castling SANs (`O-O`, `O-O-O`) are matched case-insensitively.
///
/// Results are ordered with exact matches first, then by SAN string so the
/// ghost preview is stable across frames.
pub fn san_prefix_matches(fen: &str, san_input: &str) -> Vec<SanMatch> {
    let engine = Engine::from_fen_or_start(fen);
    let input = san_input.to_ascii_uppercase();
    let mut out: Vec<SanMatch> = Vec::new();
    for mv in engine.legal_moves() {
        let san = engine.san(mv);
        let key = san_key(&san).to_ascii_uppercase();
        if key.starts_with(&input) {
            let (from, to, promotion) = Engine::move_parts(mv);
            out.push(SanMatch {
                from,
                to,
                promotion,
                san,
            });
        }
    }
    out.sort_by(|a, b| {
        let a_exact = san_key(&a.san).to_ascii_uppercase() == input;
        let b_exact = san_key(&b.san).to_ascii_uppercase() == input;
        b_exact.cmp(&a_exact).then_with(|| a.san.cmp(&b.san))
    });
    out
}

/// The single legal move whose SAN exactly equals `san_input`, if any.
/// Castling is matched case-insensitively.
pub fn resolve_san(fen: &str, san_input: &str) -> Option<SanMatch> {
    let input = san_input.to_ascii_uppercase();
    san_prefix_matches(fen, san_input)
        .into_iter()
        .find(|m| san_key(&m.san).to_ascii_uppercase() == input)
}

/// Squares highlighted by the ghost SAN preview (from + to of each candidate).
pub fn ghost_squares(model: &crate::model::Model) -> Vec<crate::chess::board::Square> {
    if model.board.san_input.is_empty() {
        return Vec::new();
    }
    let mut squares: Vec<crate::chess::board::Square> = Vec::new();
    for m in san_prefix_matches(&model.board.fen, &model.board.san_input) {
        squares.push(m.from);
        squares.push(m.to);
    }
    squares.sort_by_key(|sq| sq.0);
    squares.dedup();
    squares
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

    #[test]
    fn is_san_char_accepts_valid_symbols() {
        assert!(is_san_char('N'));
        assert!(is_san_char('f'));
        assert!(is_san_char('3'));
        assert!(is_san_char('x'));
        assert!(is_san_char('O'));
        assert!(is_san_char('-'));
        assert!(is_san_char('='));
        assert!(is_san_char('+'));
        assert!(is_san_char('#'));
        assert!(!is_san_char(' '));
        assert!(!is_san_char('z'));
    }

    #[test]
    fn nf3_matches_g1f3_and_plays() {
        let m = resolve_san(START, "Nf3").unwrap();
        assert_eq!(m.from, Square::from_alg("g1").unwrap());
        assert_eq!(m.to, Square::from_alg("f3").unwrap());
        assert_eq!(m.san, "Nf3");
    }

    #[test]
    fn o_o_is_case_insensitive() {
        let fen = "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1";
        let m = resolve_san(fen, "o-o").unwrap();
        assert_eq!(m.from, Square::from_alg("e1").unwrap());
        assert_eq!(m.to, Square::from_alg("g1").unwrap());
        assert_eq!(m.san, "O-O");
    }

    #[test]
    fn prefix_matches_return_all_candidates() {
        let matches = san_prefix_matches(START, "e");
        // e2-e4 and e2-e3 both match prefix "e".
        assert!(matches.iter().any(|m| m.san == "e4"));
        assert!(matches.iter().any(|m| m.san == "e3"));
        assert!(matches.len() >= 2);
    }

    #[test]
    fn no_match_for_garbage() {
        assert!(resolve_san(START, "zzzz").is_none());
        assert!(san_prefix_matches(START, "zzzz").is_empty());
    }
}
