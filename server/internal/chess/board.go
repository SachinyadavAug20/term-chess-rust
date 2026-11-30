package chess

// CastlingRights is a bitmask of castling availability.
type CastlingRights uint8

const (
	WhiteKingSide CastlingRights = 1 << iota
	WhiteQueenSide
	BlackKingSide
	BlackQueenSide
	NoCastling  CastlingRights = 0
	AllCastling                = WhiteKingSide | WhiteQueenSide | BlackKingSide | BlackQueenSide
)

// Has reports whether the castling right for color c on the given side is set.
func (cr CastlingRights) Has(c Color, kingSide bool) bool {
	bit := CastlingRights(0)
	switch {
	case c == White && kingSide:
		bit = WhiteKingSide
	case c == White && !kingSide:
		bit = WhiteQueenSide
	case c == Black && kingSide:
		bit = BlackKingSide
	default:
		bit = BlackQueenSide
	}
	return cr&bit != 0
}

// Set returns cr with the given right toggled on.
func (cr CastlingRights) Set(c Color, kingSide bool) CastlingRights {
	bit := CastlingRights(0)
	switch {
	case c == White && kingSide:
		bit = WhiteKingSide
	case c == White && !kingSide:
		bit = WhiteQueenSide
	case c == Black && kingSide:
		bit = BlackKingSide
	default:
		bit = BlackQueenSide
	}
	return cr | bit
}

// Clear returns cr with the given right toggled off.
func (cr CastlingRights) Clear(c Color, kingSide bool) CastlingRights {
	bit := CastlingRights(0)
	switch {
	case c == White && kingSide:
		bit = WhiteKingSide
	case c == White && !kingSide:
		bit = WhiteQueenSide
	case c == Black && kingSide:
		bit = BlackKingSide
	default:
		bit = BlackQueenSide
	}
	return cr &^ bit
}

// String renders castling rights in FEN order (KQkq), or "-".
func (cr CastlingRights) String() string {
	var b []byte
	if cr&WhiteKingSide != 0 {
		b = append(b, 'K')
	}
	if cr&WhiteQueenSide != 0 {
		b = append(b, 'Q')
	}
	if cr&BlackKingSide != 0 {
		b = append(b, 'k')
	}
	if cr&BlackQueenSide != 0 {
		b = append(b, 'q')
	}
	if len(b) == 0 {
		return "-"
	}
	return string(b)
}

// parseCastling parses a FEN castling field, or returns an error.
func parseCastling(s string) (CastlingRights, error) {
	if s == "-" {
		return NoCastling, nil
	}
	var cr CastlingRights
	seen := make(map[byte]bool)
	for i := 0; i < len(s); i++ {
		ch := s[i]
		if seen[ch] {
			return NoCastling, NewFENError("duplicate castling right " + string(ch))
		}
		seen[ch] = true
		switch ch {
		case 'K':
			cr = cr.Set(White, true)
		case 'Q':
			cr = cr.Set(White, false)
		case 'k':
			cr = cr.Set(Black, true)
		case 'q':
			cr = cr.Set(Black, false)
		default:
			return NoCastling, NewFENError("invalid castling character " + string(ch))
		}
	}
	return cr, nil
}

// Board is a chess position: piece placement, side to move, castling,
// en-passant, and the half/fullmove clocks.
type Board struct {
	squares   [64]Piece
	occupied  uint64
	side      Color
	castling  CastlingRights
	enPassant Square
	halfmove  int
	fullmove  int
	kingSq    [2]Square
}

// NewBoard returns the standard starting position.
func NewBoard() *Board {
	b := EmptyBoard()
	b.setStart()
	return b
}

// EmptyBoard returns an empty board with White to move.
func EmptyBoard() *Board {
	return &Board{
		side:      White,
		castling:  NoCastling,
		enPassant: NoSquare,
		fullmove:  1,
		kingSq:    [2]Square{NoSquare, NoSquare},
	}
}

func (b *Board) setStart() {
	start := "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"
	nb, err := ParseFEN(start)
	if err != nil {
		panic(err)
	}
	*b = *nb
}

// PieceAt returns the piece on s, or the zero piece if empty/off-board.
func (b *Board) PieceAt(s Square) Piece {
	if s == NoSquare || s < a1 || s > h8 {
		return Piece{}
	}
	return b.squares[s.index()]
}

// Place puts p on s, updating occupancy and king tracking.
func (b *Board) Place(s Square, p Piece) {
	if s == NoSquare || s < a1 || s > h8 {
		return
	}
	old := b.squares[s.index()]
	if !old.Empty() {
		b.clearOccupied(s)
	}
	b.squares[s.index()] = p
	b.setOccupied(s)
	if p.IsKing() {
		b.kingSq[p.Color] = s
	}
}

// Remove clears s.
func (b *Board) Remove(s Square) {
	if s == NoSquare || s < a1 || s > h8 {
		return
	}
	p := b.squares[s.index()]
	if p.Empty() {
		return
	}
	b.clearOccupied(s)
	b.squares[s.index()] = Piece{}
	if p.IsKing() {
		b.kingSq[p.Color] = NoSquare
	}
}

// Set replaces the piece on s without treating it as a capture (used while
// building positions from FEN).
func (b *Board) Set(s Square, p Piece) {
	b.Place(s, p)
}

func (b *Board) setOccupied(s Square)   { b.occupied |= 1 << (s.index() & 63) }
func (b *Board) clearOccupied(s Square) { b.occupied &^= 1 << (s.index() & 63) }

// Occupied returns the bitboard of occupied squares.
func (b *Board) Occupied() uint64 { return b.occupied }

// OccupiedBy returns the bitboard of squares occupied by color c.
func (b *Board) OccupiedBy(c Color) uint64 {
	var m uint64
	for _, s := range AllSquares() {
		p := b.PieceAt(s)
		if !p.Empty() && p.Color == c {
			m |= 1 << (s.index() & 63)
		}
	}
	return m
}

// Side returns the side to move.
func (b *Board) Side() Color { return b.side }

// SetSide sets the side to move.
func (b *Board) SetSide(c Color) { b.side = c }

// Castling returns the castling rights.
func (b *Board) Castling() CastlingRights { return b.castling }

// SetCastling sets the castling rights.
func (b *Board) SetCastling(cr CastlingRights) { b.castling = cr }

// EnPassant returns the en-passant target square (NoSquare if none).
func (b *Board) EnPassant() Square { return b.enPassant }

// SetEnPassant sets the en-passant target square.
func (b *Board) SetEnPassant(s Square) { b.enPassant = s }

// HasEnPassant reports whether an en-passant target is set.
func (b *Board) HasEnPassant() bool { return b.enPassant != NoSquare }

// HalfmoveClock returns the halfmove clock.
func (b *Board) HalfmoveClock() int { return b.halfmove }

// Fullmove returns the fullmove number.
func (b *Board) Fullmove() int { return b.fullmove }

// SetClocks sets the halfmove and fullmove clocks.
func (b *Board) SetClocks(halfmove, fullmove int) { b.halfmove = halfmove; b.fullmove = fullmove }

// KingSquare returns the king square of color c, or NoSquare if absent.
func (b *Board) KingSquare(c Color) Square { return b.kingSq[c] }

// PiecesOf returns the squares occupied by pieces of type t and color c.
func (b *Board) PiecesOf(t PieceType, c Color) []Square {
	var out []Square
	for _, s := range AllSquares() {
		p := b.PieceAt(s)
		if !p.Empty() && p.Type == t && p.Color == c {
			out = append(out, s)
		}
	}
	return out
}

// Clone returns a deep copy of b. Mutating the clone never affects b.
func (b *Board) Clone() *Board {
	c := &Board{
		squares:   b.squares,
		occupied:  b.occupied,
		side:      b.side,
		castling:  b.castling,
		enPassant: b.enPassant,
		halfmove:  b.halfmove,
		fullmove:  b.fullmove,
		kingSq:    b.kingSq,
	}
	return c
}

// IsAttacked reports whether square s is attacked by any piece of color by.
func (b *Board) IsAttacked(s Square, by Color) bool {
	if s == NoSquare || s < a1 || s > h8 {
		return false
	}
	for _, sq := range AllSquares() {
		p := b.PieceAt(sq)
		if p.Empty() || p.Color != by {
			continue
		}
		if b.pieceAttacks(sq, p, s) {
			return true
		}
	}
	return false
}

// pieceAttacks reports whether the piece p on sq attacks target, accounting
// for blockers on sliders. target may be occupied by any piece.
func (b *Board) pieceAttacks(sq Square, p Piece, target Square) bool {
	switch p.Type {
	case Pawn:
		dir := p.Color.PawnDir()
		for _, df := range []int{-1, 1} {
			t := sq.Shift(df, dir)
			if t == target {
				return true
			}
		}
		return false
	case Knight:
		for _, off := range [][2]int{{-1, -2}, {1, -2}, {-2, -1}, {2, -1},
			{-1, 2}, {1, 2}, {-2, 1}, {2, 1}} {
			if sq.Shift(off[0], off[1]) == target {
				return true
			}
		}
		return false
	case Bishop:
		return b.sliderAttacks(sq, target, [][]int{{-1, -1}, {-1, 1}, {1, -1}, {1, 1}})
	case Rook:
		return b.sliderAttacks(sq, target, [][]int{{-1, 0}, {1, 0}, {0, -1}, {0, 1}})
	case Queen:
		return b.sliderAttacks(sq, target, [][]int{
			{-1, -1}, {-1, 1}, {1, -1}, {1, 1},
			{-1, 0}, {1, 0}, {0, -1}, {0, 1},
		})
	case King:
		for _, df := range []int{-1, 0, 1} {
			for _, dr := range []int{-1, 0, 1} {
				if df == 0 && dr == 0 {
					continue
				}
				if sq.Shift(df, dr) == target {
					return true
				}
			}
		}
		return false
	default:
		return false
	}
}

func (b *Board) sliderAttacks(sq, target Square, dirs [][]int) bool {
	for _, d := range dirs {
		cur := sq
		for {
			nxt := cur.Shift(d[0], d[1])
			if nxt == NoSquare {
				break
			}
			if nxt == target {
				return true
			}
			if !b.PieceAt(nxt).Empty() {
				break
			}
			cur = nxt
		}
	}
	return false
}
