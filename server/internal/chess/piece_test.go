package chess

import (
	"errors"
	"testing"
)

func TestNewPieceValid(t *testing.T) {
	if len(AllPieces) != 12 {
		t.Fatalf("AllPieces = %d, want 12", len(AllPieces))
	}
	seen := make(map[Piece]bool)
	for _, p := range AllPieces {
		got, err := NewPiece(p.Type, p.Color)
		if err != nil {
			t.Errorf("NewPiece(%v, %v) = err %v", p.Type, p.Color, err)
		}
		if got != p {
			t.Errorf("NewPiece = %v, want %v", got, p)
		}
		seen[p] = true
		if !p.IsPawn() && !p.IsKnight() && !p.IsBishop() && !p.IsRook() && !p.IsQueen() && !p.IsKing() {
			t.Errorf("%v has no recognized type", p)
		}
	}
	if len(seen) != 12 {
		t.Errorf("AllPieces has duplicates: %d", len(seen))
	}
}

func TestNewPieceErrors(t *testing.T) {
	for _, tc := range []struct {
		t PieceType
		c Color
	}{
		{None, White},
		{None, Black},
		{Pawn, Color(99)},
		{King, Color(-1)},
	} {
		if _, err := NewPiece(tc.t, tc.c); err == nil {
			t.Errorf("NewPiece(%v, %v) should fail", tc.t, tc.c)
		} else if !errors.Is(err, ErrBadPiece) {
			t.Errorf("NewPiece(%v,%v) = %v, want ErrBadPiece", tc.t, tc.c, err)
		}
	}
	p, err := MustNewPiece(Queen, Black), error(nil)
	_ = err
	if p.String() != "bQ" {
		t.Errorf("MustNewPiece Queen black = %q", p.String())
	}
	if (Piece{Type: Pawn, Color: White}).FENChar() != 'P' {
		t.Errorf("white pawn FEN char")
	}
	if (Piece{Type: Queen, Color: Black}).FENChar() != 'q' {
		t.Errorf("black queen FEN char")
	}
	if (Piece{}).FENChar() != '.' {
		t.Errorf("empty FEN char")
	}
	if (Piece{}).String() != "--" {
		t.Errorf("empty string")
	}
	if White.Opposite() != Black || Black.Opposite() != White {
		t.Errorf("Opposite broken")
	}
	if White.PawnDir() != 1 || Black.PawnDir() != -1 {
		t.Errorf("PawnDir broken")
	}
	if White.PromotionRank() != 8 || Black.PromotionRank() != 1 {
		t.Errorf("PromotionRank broken")
	}
	if White.String() != "W" || Black.String() != "B" {
		t.Errorf("Color.String broken")
	}
}
