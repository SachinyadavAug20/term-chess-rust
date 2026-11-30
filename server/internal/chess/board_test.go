package chess

import (
	"testing"
)

func TestBoardStartPosition(t *testing.T) {
	b := NewBoard()
	if b.Side() != White {
		t.Errorf("side = %v, want White", b.Side())
	}
	if b.Castling() != AllCastling {
		t.Errorf("castling = %v, want AllCastling", b.Castling())
	}
	if b.EnPassant() != NoSquare {
		t.Errorf("enpassant = %v, want NoSquare", b.EnPassant())
	}
	if b.HalfmoveClock() != 0 || b.Fullmove() != 1 {
		t.Errorf("clocks = %d/%d", b.HalfmoveClock(), b.Fullmove())
	}
	if b.KingSquare(White) != e1 {
		t.Errorf("white king = %v, want e1", b.KingSquare(White))
	}
	if b.KingSquare(Black) != e8 {
		t.Errorf("black king = %v, want e8", b.KingSquare(Black))
	}
	wp := b.PiecesOf(Pawn, White)
	if len(wp) != 8 {
		t.Errorf("white pawns = %d, want 8", len(wp))
	}
	wk := b.PiecesOf(King, White)
	if len(wk) != 1 || wk[0] != e1 {
		t.Errorf("white king squares = %v", wk)
	}
	if !b.PieceAt(e1).IsKing() || b.PieceAt(e1).Color != White {
		t.Errorf("e1 = %v", b.PieceAt(e1))
	}
	if !b.PieceAt(a8).IsRook() || b.PieceAt(a8).Color != Black {
		t.Errorf("a8 = %v", b.PieceAt(a8))
	}
	if b.PieceAt(e4).Empty() != true {
		t.Errorf("e4 should be empty")
	}
	if b.Occupied() == 0 {
		t.Errorf("occupied should be nonzero")
	}
	// occupied bit count = 32
	if popcount(b.Occupied()) != 32 {
		t.Errorf("occupied count = %d", popcount(b.Occupied()))
	}
	// OccupiedBy white = 16
	if popcount(b.OccupiedBy(White)) != 16 {
		t.Errorf("white occupied count")
	}
	if popcount(b.OccupiedBy(Black)) != 16 {
		t.Errorf("black occupied count")
	}
}

func popcount(x uint64) int {
	n := 0
	for x != 0 {
		x &= x - 1
		n++
	}
	return n
}

func TestBoardPlaceRemoveClone(t *testing.T) {
	b := EmptyBoard()
	b.Place(e4, MustNewPiece(Queen, White))
	if b.PieceAt(e4) != (Piece{Type: Queen, Color: White}) {
		t.Errorf("place failed")
	}
	b.Remove(e4)
	if !b.PieceAt(e4).Empty() {
		t.Errorf("remove failed")
	}
	// clone deep: mutate clone, original must be unaffected
	b.Place(d4, MustNewPiece(Rook, Black))
	clone := b.Clone()
	clone.Remove(d4)
	clone.Place(e5, MustNewPiece(Queen, Black))
	if b.PieceAt(d4).Empty() {
		t.Errorf("clone remove affected original")
	}
	if !b.PieceAt(e5).Empty() {
		t.Errorf("clone place affected original")
	}
	if b.FEN() == clone.FEN() {
		t.Errorf("clone should diverge from original")
	}
}

func cloneBefore(c *Board) Piece { return c.PieceAt(d4) }

func TestBoardIsAttacked(t *testing.T) {
	// White pawn e4 attacks d5, f5
	b := EmptyBoard()
	b.Place(e4, MustNewPiece(Pawn, White))
	if !b.IsAttacked(d5, White) {
		t.Errorf("white pawn should attack d5")
	}
	if !b.IsAttacked(f5, White) {
		t.Errorf("white pawn should attack f5")
	}
	if b.IsAttacked(e5, White) {
		t.Errorf("white pawn should not attack straight ahead")
	}
	if b.IsAttacked(d5, Black) {
		t.Errorf("black does not attack d5 yet")
	}

	// Black pawn e5 attacks d4, f4
	b = EmptyBoard()
	b.Place(e5, MustNewPiece(Pawn, Black))
	if !b.IsAttacked(d4, Black) {
		t.Errorf("black pawn should attack d4")
	}
	if !b.IsAttacked(f4, Black) {
		t.Errorf("black pawn should attack f4")
	}

	// Knight g1 attacks f3, h3, e2
	b = EmptyBoard()
	b.Place(g1, MustNewPiece(Knight, White))
	if !b.IsAttacked(f3, White) {
		t.Errorf("knight should attack f3")
	}
	if !b.IsAttacked(h3, White) {
		t.Errorf("knight should attack h3")
	}
	if b.IsAttacked(g3, White) {
		t.Errorf("knight should not attack g3")
	}

	// Bishop c1 attacks a3, e3 diagonals; not d2 (non-diagonal)
	b = EmptyBoard()
	b.Place(c1, MustNewPiece(Bishop, White))
	if !b.IsAttacked(a3, White) {
		t.Errorf("bishop should attack a3")
	}
	if !b.IsAttacked(e3, White) {
		t.Errorf("bishop should attack e3")
	}
	if b.IsAttacked(c3, White) {
		t.Errorf("bishop should not attack c3")
	}

	// Rook h1 attacks a1 along rank 1 (clear path)
	b = EmptyBoard()
	b.Place(h1, MustNewPiece(Rook, White))
	if !b.IsAttacked(a1, White) {
		t.Errorf("rook should attack a1")
	}
	if !b.IsAttacked(h8, White) {
		t.Errorf("rook should attack h8")
	}

	// Queen d1 attacks d-file, rank, diagonals
	b = EmptyBoard()
	b.Place(d1, MustNewPiece(Queen, White))
	if !b.IsAttacked(d8, White) {
		t.Errorf("queen should attack d8")
	}
	if !b.IsAttacked(a4, White) {
		t.Errorf("queen should attack a4")
	}

	// King e1 attacks adjacent squares only
	b = EmptyBoard()
	b.Place(e1, MustNewPiece(King, White))
	if !b.IsAttacked(d1, White) {
		t.Errorf("king should attack d1")
	}
	if !b.IsAttacked(e2, White) {
		t.Errorf("king should attack e2")
	}
	if b.IsAttacked(e3, White) {
		t.Errorf("king should not attack e3")
	}
}

func TestBoardIsAttackedBlockers(t *testing.T) {
	b := EmptyBoard()
	b.Place(a1, MustNewPiece(Rook, White))
	b.Place(c1, MustNewPiece(Bishop, White)) // blocker
	if !b.IsAttacked(b1, White) {
		t.Errorf("rook should attack b1 before blocker")
	}
	if !b.IsAttacked(c1, White) {
		t.Errorf("rook should attack blocker square c1")
	}
	if b.IsAttacked(e1, White) {
		t.Errorf("rook blocked at c1, should not attack e1")
	}
	// black blocker too
	b2 := EmptyBoard()
	b2.Place(a1, MustNewPiece(Rook, White))
	b2.Place(c1, MustNewPiece(Pawn, Black))
	if !b2.IsAttacked(b1, White) {
		t.Errorf("rook should attack b1")
	}
	if b2.IsAttacked(d1, White) {
		t.Errorf("rook should not attack d1 past black blocker")
	}
	// queen blocked by own piece
	b3 := EmptyBoard()
	b3.Place(d1, MustNewPiece(Queen, White))
	b3.Place(d4, MustNewPiece(Pawn, White))
	if !b3.IsAttacked(d3, White) {
		t.Errorf("queen should attack d3 before blocker")
	}
	if b3.IsAttacked(d6, White) {
		t.Errorf("queen should not attack d6 past own blocker")
	}
	// enemy piece does not block line-of-sight to the square it occupies
	b4 := EmptyBoard()
	b4.Place(d1, MustNewPiece(Rook, White))
	b4.Place(d5, MustNewPiece(Pawn, Black))
	if !b4.IsAttacked(d5, White) {
		t.Errorf("rook should attack the square an enemy occupies")
	}
}

func TestBoardCloneDeep(t *testing.T) {
	b := NewBoard()
	clone := b.Clone()
	clone.Place(e4, MustNewPiece(Queen, White))
	clone.Remove(e1)
	if b.PieceAt(e4).Empty() != true {
		t.Errorf("clone place leaked to original")
	}
	if b.PieceAt(e1).IsKing() != true {
		t.Errorf("clone remove leaked to original")
	}
	if b.FEN() == clone.FEN() {
		t.Errorf("clone should diverge from original")
	}
	// FEN equality when untouched
	b2 := NewBoard()
	c2 := b2.Clone()
	if b2.FEN() != c2.FEN() {
		t.Errorf("untouched clones should have equal FEN")
	}
}

func TestBoardSetSideAndClocks(t *testing.T) {
	b := EmptyBoard()
	b.SetSide(Black)
	if b.Side() != Black {
		t.Errorf("side not black")
	}
	b.SetCastling(WhiteKingSide | BlackQueenSide)
	if !b.Castling().Has(White, true) || !b.Castling().Has(Black, false) {
		t.Errorf("castling bits wrong")
	}
	if b.Castling().Has(White, false) || b.Castling().Has(Black, true) {
		t.Errorf("castling has extra bits")
	}
	b.SetEnPassant(e6)
	if b.EnPassant() != e6 || !b.HasEnPassant() {
		t.Errorf("enpassant wrong")
	}
	b.SetClocks(5, 10)
	if b.HalfmoveClock() != 5 || b.Fullmove() != 10 {
		t.Errorf("clocks wrong")
	}
}

func TestCastlingString(t *testing.T) {
	if AllCastling.String() != "KQkq" {
		t.Errorf("all castling = %q", AllCastling.String())
	}
	if NoCastling.String() != "-" {
		t.Errorf("none castling = %q", NoCastling.String())
	}
	if (WhiteKingSide | BlackQueenSide).String() != "Kq" {
		t.Errorf("mixed = %q", (WhiteKingSide | BlackQueenSide).String())
	}
}
