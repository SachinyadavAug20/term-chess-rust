// Package chess implements a pure Go chess engine: board, move generation,
// legality, SAN, FEN, and Zobrist hashing. It imports no net, database/sql,
// os, log, or time packages.
package chess

// Square is a board square index in the 0..63 range, mapped rank-first:
// square = (rank-1)*8 + (file-1), so a1 = 0 and h8 = 63.
type Square int

const (
	a1 Square = iota
	b1
	c1
	d1
	e1
	f1
	g1
	h1
	a2
	b2
	c2
	d2
	e2
	f2
	g2
	h2
	a3
	b3
	c3
	d3
	e3
	f3
	g3
	h3
	a4
	b4
	c4
	d4
	e4
	f4
	g4
	h4
	a5
	b5
	c5
	d5
	e5
	f5
	g5
	h5
	a6
	b6
	c6
	d6
	e6
	f6
	g6
	h6
	a7
	b7
	c7
	d7
	e7
	f7
	g7
	h7
	a8
	b8
	c8
	d8
	e8
	f8
	g8
	h8

	// NoSquare is a sentinel for "no square" (e.g. no en-passant target).
	NoSquare = -1
)

var files = "abcdefgh"

// ErrBadSquare is returned for square values outside 0..63 or malformed
// algebraic notation.
var ErrBadSquare = newSquareError("bad square")

type squareError struct{ msg string }

func newSquareError(msg string) *squareError { return &squareError{msg: msg} }

func (e *squareError) Error() string { return e.msg }

// File returns the 1-based file (1=a .. 8=h) of s, or 0 if s is invalid.
func (s Square) File() int {
	if s < a1 || s > h8 {
		return 0
	}
	return int(s%8) + 1
}

// Rank returns the 1-based rank (1=1 .. 8=8) of s, or 0 if s is invalid.
func (s Square) Rank() int {
	if s < a1 || s > h8 {
		return 0
	}
	return int(s/8) + 1
}

// String renders s as algebraic notation (e.g. "e4") or "?" if invalid.
func (s Square) String() string {
	if s < a1 || s > h8 {
		return "?"
	}
	return string(files[s%8]) + string(rune('1'+s/8))
}

// ParseSquare parses algebraic notation (e.g. "e4") into a Square.
func ParseSquare(s string) (Square, error) {
	if len(s) != 2 {
		return NoSquare, ErrBadSquare
	}
	f := byte(s[0])
	r := byte(s[1])
	if f < 'a' || f > 'h' || r < '1' || r > '8' {
		return NoSquare, ErrBadSquare
	}
	return Square((r-'1')*8 + (f - 'a')), nil
}

// MustParseSquare is like ParseSquare but panics on error. For tests only.
func MustParseSquare(s string) Square {
	sq, err := ParseSquare(s)
	if err != nil {
		panic(err)
	}
	return sq
}

// AllSquares returns all 64 squares in index order.
func AllSquares() []Square {
	sq := make([]Square, 64)
	for i := range sq {
		sq[i] = Square(i)
	}
	return sq
}

// Shift moves s by df files and dr ranks; returns NoSquare if off the board.
func (s Square) Shift(df, dr int) Square {
	if s == NoSquare {
		return NoSquare
	}
	f := int(s%8) + df
	r := int(s/8) + dr
	if f < 0 || f > 7 || r < 0 || r > 7 {
		return NoSquare
	}
	return Square(r*8 + f)
}

// IsWhitePromotionRank reports whether s is the white promotion rank (8).
func (s Square) IsWhitePromotionRank() bool { return s >= a8 && s <= h8 }

// IsBlackPromotionRank reports whether s is the black promotion rank (1).
func (s Square) IsBlackPromotionRank() bool { return s >= a1 && s <= h1 }

// FrontRank returns the rank a pawn of color c is on counted from its own side.
func (s Square) FrontRank(c Color) int {
	if c == White {
		return int(s/8) + 1
	}
	return 8 - int(s/8)
}

// Distance returns the Chebyshev distance between two squares.
func (s Square) Distance(t Square) int {
	df := abs(int(s%8) - int(t%8))
	dr := abs(int(s/8) - int(t/8))
	if df > dr {
		return df
	}
	return dr
}

func abs(x int) int {
	if x < 0 {
		return -x
	}
	return x
}

// index returns the raw 0..63 index.
func (s Square) index() int { return int(s) }
