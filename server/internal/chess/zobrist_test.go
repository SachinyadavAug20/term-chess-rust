package chess

import (
	"testing"
)

func TestZobristDeterministic(t *testing.T) {
	z1 := NewZobrist(42)
	z2 := NewZobrist(42)
	b := NewBoard()
	if z1.Hash(b) != z2.Hash(b) {
		t.Errorf("same seed must produce same hash")
	}
	z3 := NewZobrist(43)
	if z3.Hash(b) == z1.Hash(b) {
		t.Errorf("different seed should differ (extremely unlikely collision)")
	}
	if z1.Hash(NewBoard()) == z1.Hash(EmptyBoard()) {
		t.Errorf("different positions should differ")
	}
}

func TestZobristSideToMove(t *testing.T) {
	z := NewZobrist(7)
	b := EmptyBoard()
	h := z.Hash(b)
	b.SetSide(Black)
	if h == z.Hash(b) {
		t.Errorf("side flip must change hash")
	}
}

func TestZobristIncrementalMatchesFull(t *testing.T) {
	z := NewZobrist(99)
	b := EmptyBoard()
	b.SetSide(Black)
	b.Place(e1, MustNewPiece(King, White))
	b.Place(e8, MustNewPiece(King, Black))
	b.Place(d1, MustNewPiece(Rook, White))
	b.Place(d8, MustNewPiece(Rook, Black))
	b.Place(e4, MustNewPiece(Pawn, White))
	b.Place(e5, MustNewPiece(Pawn, Black))
	b.SetCastling(NoCastling)

	// Baseline: full hash.
	incre := z.Hash(b)

	// White rook d1 -> d4 (no capture), side stays Black? No: a move flips side.
	// UpdateMove flips side, so model a full ply: rook d1-d4 then side already Black->White.
	incre = z.UpdateMove(incre, d1, d4,
		MustNewPiece(Rook, White), Piece{},
		b.Castling(), b.Castling(),
		NoSquare, NoSquare)
	b.Remove(d1)
	b.Place(d4, MustNewPiece(Rook, White))
	b.SetSide(White)
	if incre != z.Hash(b) {
		t.Errorf("rook move: incremental %x != full %x", incre, z.Hash(b))
	}

	// Black pawn e5 captures white pawn e4; side flips back to Black.
	incre = z.UpdateMove(incre, e5, e4,
		MustNewPiece(Pawn, Black), MustNewPiece(Pawn, White),
		b.Castling(), b.Castling(),
		NoSquare, NoSquare)
	b.Remove(e5)
	b.Remove(e4)
	b.Place(e4, MustNewPiece(Pawn, Black))
	b.SetSide(Black)
	if incre != z.Hash(b) {
		t.Errorf("capture+sideflip: incremental %x != full %x", incre, z.Hash(b))
	}

	// En-passant key change without a piece move.
	oldEP := b.EnPassant()
	b.SetEnPassant(e6)
	incre = z.XorEP(incre, oldEP)
	incre = z.XorEP(incre, b.EnPassant())
	if incre != z.Hash(b) {
		t.Errorf("ep change: incremental %x != full %x", incre, z.Hash(b))
	}
	// restore ep and keep the running hash in sync
	b.SetEnPassant(oldEP)
	incre = z.XorEP(incre, e6)

	// Castling rights change without a piece move.
	oldCR := b.Castling()
	b.SetCastling(WhiteKingSide)
	incre = z.XorCastling(incre, oldCR, b.Castling())
	if incre != z.Hash(b) {
		t.Errorf("castling change: incremental %x != full %x", incre, z.Hash(b))
	}
	b.SetCastling(oldCR)
}

func TestZobristCastlingEP(t *testing.T) {
	z := NewZobrist(5)
	b := EmptyBoard()
	b.Place(e1, MustNewPiece(King, White))
	b.Place(h1, MustNewPiece(Rook, White))
	b.Place(e8, MustNewPiece(King, Black))
	b.Place(a8, MustNewPiece(Rook, Black))
	b.SetCastling(AllCastling)
	base := z.Hash(b)
	// Lose castling rights changes hash.
	b2 := b.Clone()
	b2.SetCastling(NoCastling)
	if base == z.Hash(b2) {
		t.Errorf("castling change should change hash")
	}
	// EP key.
	b3 := b.Clone()
	b3.SetEnPassant(e6)
	if base == z.Hash(b3) {
		t.Errorf("ep change should change hash")
	}
	if b3.EnPassant() != e6 {
		t.Errorf("ep not set")
	}
}
