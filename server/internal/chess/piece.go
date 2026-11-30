package chess

// PieceType is the kind of a piece.
type PieceType int

const (
	None PieceType = iota
	Pawn
	Knight
	Bishop
	Rook
	Queen
	King
)

// String renders the piece type as a single FEN letter (uppercase = white).
func (t PieceType) String() string {
	switch t {
	case Pawn:
		return "P"
	case Knight:
		return "N"
	case Bishop:
		return "B"
	case Rook:
		return "R"
	case Queen:
		return "Q"
	case King:
		return "K"
	default:
		return " "
	}
}

// fenChar returns the FEN character for a piece of the given color.
func (t PieceType) fenChar(c Color) byte {
	ch := byte(t.String()[0])
	if c == Black {
		ch += 'a' - 'A'
	}
	return ch
}

// Color is the side of a piece or the side to move.
type Color int

const (
	White Color = iota
	Black
)

// Opposite returns the opposing color.
func (c Color) Opposite() Color {
	if c == White {
		return Black
	}
	return White
}

// String renders the color as "W" or "B".
func (c Color) String() string {
	if c == White {
		return "W"
	}
	return "B"
}

// PawnDir returns the direction a pawn of color c moves (+1 toward rank 8,
// -1 toward rank 1).
func (c Color) PawnDir() int {
	if c == White {
		return 1
	}
	return -1
}

// PromotionRank returns the rank at which a pawn of color c promotes.
func (c Color) PromotionRank() int {
	if c == White {
		return 8
	}
	return 1
}

// Piece is a chess piece: a type and a color.
type Piece struct {
	Type  PieceType
	Color Color
}

// Empty reports whether p is the zero (no-piece) value.
func (p Piece) Empty() bool { return p.Type == None }

// String renders p as e.g. "WK", "bq", or "--" for none.
func (p Piece) String() string {
	if p.Empty() {
		return "--"
	}
	prefix := "W"
	if p.Color == Black {
		prefix = "b"
	}
	return prefix + p.Type.String()
}

// FENChar returns the FEN character for p ('.' for none).
func (p Piece) FENChar() byte {
	if p.Empty() {
		return '.'
	}
	return p.Type.fenChar(p.Color)
}

// IsPawn, IsKnight, IsBishop, IsRook, IsQueen, IsKing report the piece type.
func (p Piece) IsPawn() bool   { return p.Type == Pawn }
func (p Piece) IsKnight() bool { return p.Type == Knight }
func (p Piece) IsBishop() bool { return p.Type == Bishop }
func (p Piece) IsRook() bool   { return p.Type == Rook }
func (p Piece) IsQueen() bool  { return p.Type == Queen }
func (p Piece) IsKing() bool   { return p.Type == King }
