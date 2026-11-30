package chess

import "strings"

// Move is a pseudo-legal move: origin, destination, and optional promotion
// piece. Captures, en-passant and castling are derived from From/To and the
// board state at generation time.
type Move struct {
	From      Square
	To        Square
	Promotion PieceType
}

// NullMove represents a no-op move (used for passing turns).
var NullMove = Move{From: NoSquare, To: NoSquare}

// UCI renders the move in Universal Chess Interface notation, e.g. e2e4,
// e7e8q, e1g1. Null move renders as "0000".
func (m Move) UCI() string {
	if m.From == NoSquare || m.To == NoSquare {
		return "0000"
	}
	s := m.From.String() + m.To.String()
	if m.Promotion != None {
		s += strings.ToLower(m.Promotion.String())
	}
	return s
}

// ParseUCI parses a UCI move string. Accepts e2e4, e7e8q, e1g1 and the null
// move 0000. Rejects off-board squares, origin==destination, and invalid
// promotion pieces (e.g. e2e4k).
func ParseUCI(s string) (Move, error) {
	if s == "0000" {
		return NullMove, nil
	}
	if len(s) != 4 && len(s) != 5 {
		return Move{}, ErrBadUCI
	}
	from, err := ParseSquare(s[0:2])
	if err != nil {
		return Move{}, ErrBadUCI
	}
	to, err := ParseSquare(s[2:4])
	if err != nil {
		return Move{}, ErrBadUCI
	}
	if from == to {
		return Move{}, ErrBadUCI
	}
	var promo PieceType
	if len(s) == 5 {
		switch strings.ToLower(s[4:]) {
		case "q":
			promo = Queen
		case "r":
			promo = Rook
		case "b":
			promo = Bishop
		case "n":
			promo = Knight
		default:
			return Move{}, ErrBadUCI
		}
	}
	return Move{From: from, To: to, Promotion: promo}, nil
}

// ErrBadUCI is returned for malformed UCI move strings.
var ErrBadUCI = newUCIError("bad uci move")

type uciError struct{ msg string }

func newUCIError(msg string) *uciError { return &uciError{msg: msg} }

func (e *uciError) Error() string { return "uci: " + e.msg }

// String renders the move as e.g. "e2e4" or "e7e8q".
func (m Move) String() string { return m.UCI() }

// IsCastle reports whether the move is a castling move (king two squares
// horizontally on the same rank).
func (m Move) IsCastle() bool {
	return m.From != NoSquare && m.To != NoSquare &&
		m.From.Rank() == m.To.Rank() && abs(m.From.File()-m.To.File()) == 2
}

// IsCapture reports whether the move captures a piece on the destination
// square of b (or is an en-passant capture).
func (m Move) IsCapture(b *Board) bool {
	if m.From == NoSquare || m.To == NoSquare {
		return false
	}
	if !b.PieceAt(m.To).Empty() {
		return true
	}
	if m.IsEP(b) {
		return true
	}
	return false
}

// IsEP reports whether the move is an en-passant capture on b.
func (m Move) IsEP(b *Board) bool {
	return b.HasEnPassant() && m.To == b.EnPassant() &&
		b.PieceAt(m.From).IsPawn() && m.From.File() != m.To.File()
}

// promotion piece types in a fixed order.
var PromotionPieces = []PieceType{Queen, Rook, Bishop, Knight}
