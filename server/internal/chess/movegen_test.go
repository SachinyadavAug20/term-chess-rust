package chess

import (
	"testing"
)

func TestPseudoStartCount(t *testing.T) {
	b := NewBoard()
	ml := &MoveList{}
	PseudoLegalMoves(b, ml)
	if ml.Len() != 20 {
		t.Errorf("white pseudo moves from start = %d, want 20", ml.Len())
	}
	for i := 0; i < ml.Len(); i++ {
		m := ml.Get(i)
		if m.UCI() == "0000" {
			t.Errorf("null move should not be generated")
		}
	}
	// Black to move.
	b.SetSide(Black)
	ml.Clear()
	PseudoLegalMoves(b, ml)
	if ml.Len() != 20 {
		t.Errorf("black pseudo moves from start = %d, want 20", ml.Len())
	}
}

func TestPseudoPawns(t *testing.T) {
	// White pawn e2: e3, e4.
	b := EmptyBoard()
	b.Place(e2, MustNewPiece(Pawn, White))
	b.SetSide(White)
	ml := &MoveList{}
	PseudoLegalMoves(b, ml)
	want := []string{"e2e3", "e2e4"}
	got := uciStrings(ml)
	if !sameStrings(got, want) {
		t.Errorf("white e2 pawn = %v, want %v", got, want)
	}
	// White pawn e7: promotions e8q/r/b/n (4 moves).
	b = EmptyBoard()
	b.Place(e7, MustNewPiece(Pawn, White))
	b.SetSide(White)
	ml.Clear()
	PseudoLegalMoves(b, ml)
	got = uciStrings(ml)
	want = []string{"e7e8q", "e7e8r", "e7e8b", "e7e8n"}
	if !sameStrings(got, want) {
		t.Errorf("white e7 pawn = %v, want %v", got, want)
	}
	// Black pawn e2: promotions e1q/r/b/n.
	b = EmptyBoard()
	b.Place(e2, MustNewPiece(Pawn, Black))
	b.SetSide(Black)
	ml.Clear()
	PseudoLegalMoves(b, ml)
	got = uciStrings(ml)
	want = []string{"e2e1q", "e2e1r", "e2e1b", "e2e1n"}
	if !sameStrings(got, want) {
		t.Errorf("black e2 pawn = %v, want %v", got, want)
	}
	// Pawn capture.
	b = EmptyBoard()
	b.Place(e5, MustNewPiece(Pawn, White))
	b.Place(d6, MustNewPiece(Pawn, Black))
	b.SetSide(White)
	ml.Clear()
	PseudoLegalMoves(b, ml)
	if !containsUCI(ml, "e5d6") {
		t.Errorf("white e5 should capture d6, got %v", uciStrings(ml))
	}
	// No capture straight ahead.
	b = EmptyBoard()
	b.Place(e5, MustNewPiece(Pawn, White))
	b.Place(d6, MustNewPiece(Pawn, White))
	b.SetSide(White)
	ml.Clear()
	PseudoLegalMoves(b, ml)
	if containsUCI(ml, "e5d6") {
		t.Errorf("should not capture own piece")
	}
}

func TestPseudoEnPassant(t *testing.T) {
	// White e2-e4, black d7-d5: ep d6? Actually set ep directly.
	b := EmptyBoard()
	b.Place(e5, MustNewPiece(Pawn, White))
	b.Place(d7, MustNewPiece(Pawn, Black))
	b.SetSide(White)
	// No ep set: white e5 cannot capture d6 via ep (d6 empty, not ep).
	ml := &MoveList{}
	PseudoLegalMoves(b, ml)
	if containsUCI(ml, "e5d6") {
		t.Errorf("no ep capture without ep target")
	}
	// Set ep to d6 (black just played d7-d5). White e5xd6 ep.
	b.SetEnPassant(d6)
	ml.Clear()
	PseudoLegalMoves(b, ml)
	if !containsUCI(ml, "e5d6") {
		t.Errorf("ep capture e5d6 should be generated, got %v", uciStrings(ml))
	}
	// Black to move with ep e3: black e4xd3 ep? ep e3 means white just played e2-e4.
	b2 := EmptyBoard()
	b2.Place(e4, MustNewPiece(Pawn, Black))
	b2.SetEnPassant(e3)
	b2.SetSide(Black)
	ml.Clear()
	PseudoLegalMoves(b2, ml)
	if !containsUCI(ml, "e4e3") {
		t.Errorf("black ep e4e3 should be generated, got %v", uciStrings(ml))
	}
}

func TestPseudoCastling(t *testing.T) {
	// Cleared back rank: king + rooks, empty path.
	mk := func() *Board {
		b := EmptyBoard()
		b.Place(e1, MustNewPiece(King, White))
		b.Place(h1, MustNewPiece(Rook, White))
		b.Place(a1, MustNewPiece(Rook, White))
		b.SetSide(White)
		b.SetCastling(AllCastling)
		return b
	}
	b := mk()
	ml := &MoveList{}
	PseudoLegalMoves(b, ml)
	if !containsUCI(ml, "e1g1") {
		t.Errorf("white kingside castle should be generated, got %v", uciStrings(ml))
	}
	if !containsUCI(ml, "e1c1") {
		t.Errorf("white queenside castle should be generated (path incl b1), got %v", uciStrings(ml))
	}
	// No castling rights -> none.
	b2 := mk()
	b2.SetCastling(NoCastling)
	ml.Clear()
	PseudoLegalMoves(b2, ml)
	if containsUCI(ml, "e1g1") || containsUCI(ml, "e1c1") {
		t.Errorf("no castling without rights")
	}
	// Block queenside path at b1.
	b3 := mk()
	b3.Place(b1, MustNewPiece(Pawn, Black))
	ml.Clear()
	PseudoLegalMoves(b3, ml)
	if containsUCI(ml, "e1c1") {
		t.Errorf("queenside castle blocked by b1")
	}
	if !containsUCI(ml, "e1g1") {
		t.Errorf("kingside castle still OK, got %v", uciStrings(ml))
	}
	// Rook missing -> no kingside.
	b4 := mk()
	b4.Remove(h1)
	ml.Clear()
	PseudoLegalMoves(b4, ml)
	if containsUCI(ml, "e1g1") {
		t.Errorf("no kingside castle without rook")
	}
	// King not on home.
	b5 := mk()
	b5.Remove(e1)
	b5.Place(d1, MustNewPiece(King, White))
	ml.Clear()
	PseudoLegalMoves(b5, ml)
	if containsUCI(ml, "e1g1") || containsUCI(ml, "e1c1") {
		t.Errorf("king off home: no castle")
	}
	// Black castling.
	b6 := mk()
	b6.Place(e8, MustNewPiece(King, Black))
	b6.Place(h8, MustNewPiece(Rook, Black))
	b6.Place(a8, MustNewPiece(Rook, Black))
	b6.Remove(e1) // remove white king so side black has own king...
	// simpler: fresh black-only board
	b7 := EmptyBoard()
	b7.Place(e8, MustNewPiece(King, Black))
	b7.Place(h8, MustNewPiece(Rook, Black))
	b7.Place(a8, MustNewPiece(Rook, Black))
	b7.SetSide(Black)
	b7.SetCastling(AllCastling)
	ml.Clear()
	PseudoLegalMoves(b7, ml)
	if !containsUCI(ml, "e8g8") || !containsUCI(ml, "e8c8") {
		t.Errorf("black castles missing, got %v", uciStrings(ml))
	}
}

func TestPseudoPiecesAllOrigins(t *testing.T) {
	// Compare per-origin pseudo-legal move counts on an empty board against a
	// brute-force reference for every piece from all 64 origins.
	for _, s := range AllSquares() {
		for _, tc := range []struct {
			t    PieceType
			c    Color
			want int
		}{
			{Pawn, White, pawnRef(s, White)},
			{Pawn, Black, pawnRef(s, Black)},
			{Knight, White, knightRef(s)},
			{Bishop, White, bishopRef(s)},
			{Rook, White, rookRef(s)},
			{Queen, White, queenRef(s)},
			{King, White, kingRef(s)},
		} {
			b := EmptyBoard()
			b.Place(s, MustNewPiece(tc.t, tc.c))
			b.SetSide(tc.c)
			ml := &MoveList{}
			PseudoLegalMoves(b, ml)
			if ml.Len() != tc.want {
				t.Errorf("%v on %s (%v) = %d, want %d", tc.t, s, tc.c, ml.Len(), tc.want)
			}
		}
	}
}

func pawnRef(s Square, c Color) int {
	dir := c.PawnDir()
	one := s.Shift(0, dir)
	count := 0
	if one != NoSquare {
		if one.Rank() == c.PromotionRank() {
			count += 4
		} else {
			count++
			if (c == White && s.Rank() == 2) || (c == Black && s.Rank() == 7) {
				two := one.Shift(0, dir)
				if two != NoSquare {
					count++
				}
			}
		}
	}
	// Captures: empty board -> none.
	return count
}

func knightRef(s Square) int { return len(KnightAttacks[s.index()]) }
func bishopRef(s Square) int {
	n := 0
	for _, d := range []int{1, 3, 5, 7} {
		n += len(Rays[d][s.index()])
	}
	return n
}
func rookRef(s Square) int {
	n := 0
	for _, d := range []int{0, 2, 4, 6} {
		n += len(Rays[d][s.index()])
	}
	return n
}
func queenRef(s Square) int {
	n := 0
	for _, d := range []int{0, 1, 2, 3, 4, 5, 6, 7} {
		n += len(Rays[d][s.index()])
	}
	return n
}
func kingRef(s Square) int { return len(KingAttacks[s.index()]) }

func TestPerftDepth1and2(t *testing.T) {
	b := NewBoard()
	if got := perftPseudo(b, 1); got != 20 {
		t.Errorf("perft depth 1 = %d, want 20", got)
	}
	if got := perftPseudo(b, 2); got != 400 {
		t.Errorf("perft depth 2 = %d, want 400", got)
	}
}

func perftPseudo(b *Board, depth int) int {
	if depth == 0 {
		return 1
	}
	ml := &MoveList{}
	PseudoLegalMoves(b, ml)
	total := 0
	for i := 0; i < ml.Len(); i++ {
		nb := applyPseudo(b, ml.Get(i))
		total += perftPseudo(nb, depth-1)
	}
	return total
}

// applyPseudo applies a pseudo move to a clone of b (no legality filtering).
func applyPseudo(b *Board, m Move) *Board {
	nb := b.Clone()
	p := nb.PieceAt(m.From)
	nb.Remove(m.From)
	nb.Place(m.To, p)
	if m.IsCastle() && p.IsKing() {
		var fromRook, toRook Square
		rankBase := (m.To.Rank() - 1) * 8
		if m.To.File() == 6 { // g-file: kingside, rook h->f
			fromRook = Square(rankBase + 7)
			toRook = Square(rankBase + 5)
		} else { // c-file: queenside, rook a->d
			fromRook = Square(rankBase + 0)
			toRook = Square(rankBase + 3)
		}
		rook := nb.PieceAt(fromRook)
		nb.Remove(fromRook)
		nb.Place(toRook, rook)
	}
	if m.IsEP(b) {
		captured := Square((m.From.Rank()-1)*8 + (m.To.File() - 1))
		nb.Remove(captured)
	}
	nb.SetEnPassant(NoSquare)
	if p.IsPawn() && m.From.Distance(m.To) == 2 {
		midRank := (m.From.Rank() + m.To.Rank()) / 2
		nb.SetEnPassant(Square((midRank-1)*8 + (m.From.File() - 1)))
	}
	nb.SetSide(nb.Side().Opposite())
	return nb
}

func uciStrings(ml *MoveList) []string {
	out := make([]string, 0, ml.Len())
	for i := 0; i < ml.Len(); i++ {
		out = append(out, ml.Get(i).UCI())
	}
	return out
}

func containsUCI(ml *MoveList, want string) bool {
	for i := 0; i < ml.Len(); i++ {
		if ml.Get(i).UCI() == want {
			return true
		}
	}
	return false
}

func sameStrings(a, b []string) bool {
	if len(a) != len(b) {
		return false
	}
	for _, x := range a {
		found := false
		for _, y := range b {
			if x == y {
				found = true
				break
			}
		}
		if !found {
			return false
		}
	}
	return true
}

func BenchmarkPseudoMoves(b *testing.B) {
	board := NewBoard()
	ml := &MoveList{}
	for i := 0; i < b.N; i++ {
		PseudoLegalMoves(board, ml)
	}
}
