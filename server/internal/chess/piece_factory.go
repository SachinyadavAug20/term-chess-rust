package chess

// AllPieces returns the 12 valid (type, color) combinations.
var AllPieces = func() []Piece {
	out := make([]Piece, 0, 12)
	for _, t := range []PieceType{Pawn, Knight, Bishop, Rook, Queen, King} {
		for _, c := range []Color{White, Black} {
			out = append(out, Piece{Type: t, Color: c})
		}
	}
	return out
}()

// NewPiece constructs a validated piece. None and out-of-range colors error.
func NewPiece(t PieceType, c Color) (Piece, error) {
	if t == None {
		return Piece{}, ErrBadPiece
	}
	if c != White && c != Black {
		return Piece{}, ErrBadPiece
	}
	return Piece{Type: t, Color: c}, nil
}

// ErrBadPiece is returned for invalid piece construction.
var ErrBadPiece = newPieceError("bad piece")

type pieceError struct{ msg string }

func newPieceError(msg string) *pieceError { return &pieceError{msg: msg} }

func (e *pieceError) Error() string { return e.msg }

// MustNewPiece is like NewPiece but panics on error. For tests only.
func MustNewPiece(t PieceType, c Color) Piece {
	p, err := NewPiece(t, c)
	if err != nil {
		panic(err)
	}
	return p
}
