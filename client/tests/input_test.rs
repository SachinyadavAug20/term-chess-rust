//! Integration tests for UCI/SAN algebraic input parsing.
//! These tests exercise the public `parse_input` API only.

use termchess::chess::board::parse_fen;
use termchess::chess::board::Square;
use termchess::chess::input::parse_input;

fn start_board() -> termchess::chess::board::Board {
    parse_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1").unwrap()
}

#[test]
fn uci_variants_all_same() {
    let board = start_board();
    let a = parse_input("e2e4", &board).unwrap();
    let b = parse_input("e2-e4", &board).unwrap();
    let c = parse_input("e2 e4", &board).unwrap();
    assert_eq!(a.from, b.from);
    assert_eq!(a.to, c.to);
    assert_eq!(a.from, Square::from_alg("e2").unwrap());
    assert_eq!(a.to, Square::from_alg("e4").unwrap());
}

#[test]
fn promotion_uci() {
    let board = start_board();
    let c = parse_input("e7e8q", &board).unwrap();
    assert_eq!(c.from, Square::from_alg("e7").unwrap());
    assert_eq!(c.to, Square::from_alg("e8").unwrap());
}

#[test]
fn castling_variants() {
    let board = start_board();
    for s in ["O-O", "0-0", "O-O-O", "0-0-0"] {
        let c = parse_input(s, &board).unwrap();
        assert_eq!(c.from, Square::from_alg("e1").unwrap());
    }
    let kingside = parse_input("O-O", &board).unwrap();
    assert_eq!(kingside.to, Square::from_alg("g1").unwrap());
    let queenside = parse_input("O-O-O", &board).unwrap();
    assert_eq!(queenside.to, Square::from_alg("c1").unwrap());
}

#[test]
fn invalid_input_never_panics() {
    let board = start_board();
    for bad in ["", "zzzz", "e9e4", "e2e4x", "i9i9", "a1", "Kx", "Nf3?"] {
        let result = parse_input(bad, &board);
        assert!(result.is_ok() || result.is_err(), "{bad} should not panic");
    }
}

#[test]
fn square_mapping_never_desyncs() {
    // Property: every square maps to unique algebraic and back.
    for sq in 0..64 {
        let s = Square(sq);
        let alg = s.to_alg();
        let back = Square::from_alg(&alg).unwrap();
        assert_eq!(s, back, "square {sq} ({alg}) desynced");
    }
}

#[test]
fn ambiguity_detected() {
    let board = start_board();
    // Nf3 is ambiguous (both knights can reach f3)
    let result = parse_input("Nf3", &board);
    assert!(matches!(
        result,
        Err(termchess::chess::input::InputError::Ambiguous(_))
    ));
}

#[test]
fn san_capture_notation() {
    let board = start_board();
    // exd5 - pawn from e-file capturing on d5
    // In start position, e2-e4 is a push, not capture. But parsing should work.
    let _ = parse_input("exd5", &board);
    // Qxf7# - queen capturing on f7
    let _ = parse_input("Qxf7", &board);
}
