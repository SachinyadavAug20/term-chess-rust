package chess

import (
	"errors"
	"testing"
)

func TestSquareRoundTrip(t *testing.T) {
	for _, s := range AllSquares() {
		got, err := ParseSquare(s.String())
		if err != nil {
			t.Fatalf("ParseSquare(%q) failed: %v", s, err)
		}
		if got != s {
			t.Errorf("ParseSquare(%q) = %v, want %v", s, got, s)
		}
		if got.File() < 1 || got.File() > 8 {
			t.Errorf("File(%v) = %d", got, got.File())
		}
		if got.Rank() < 1 || got.Rank() > 8 {
			t.Errorf("Rank(%v) = %d", got, got.Rank())
		}
	}
	// a1 = 0, h1 = 7, a8 = 56, h8 = 63
	if a1 != 0 || h1 != 7 || a8 != 56 || h8 != 63 {
		t.Fatalf("unexpected square constants")
	}
	if e4, err := ParseSquare("e4"); err != nil || e4 != 28 {
		t.Errorf("e4 = %v, want 20", e4)
	}
}

func TestSquareInvalid(t *testing.T) {
	for _, bad := range []string{"", "e", "e44", "i4", "e9", "a0", "E4", "e4 ", " i4"} {
		if _, err := ParseSquare(bad); err == nil {
			t.Errorf("ParseSquare(%q) should fail", bad)
		} else if !errors.Is(err, ErrBadSquare) {
			t.Errorf("ParseSquare(%q) = %v, want ErrBadSquare", bad, err)
		}
	}
	if Square(NoSquare).File() != 0 || Square(NoSquare).Rank() != 0 || Square(NoSquare).String() != "?" {
		t.Errorf("NoSquare misbehaves")
	}
}

func TestSquareShift(t *testing.T) {
	if e4.Shift(1, 1) != f5 {
		t.Errorf("e4.Shift(1,1) = %v, want f5", e4.Shift(1, 1))
	}
	if e4.Shift(0, -1) != e3 {
		t.Errorf("e4.Shift(0,-1) = %v, want e3", e4.Shift(0, -1))
	}
	if e4.Shift(2, 0) != g4 {
		t.Errorf("e4.Shift(2,0) = %v, want g4", e4.Shift(2, 0))
	}
	if a1.Shift(-1, 0) != NoSquare {
		t.Errorf("a1 off-board should be NoSquare")
	}
	if h8.Shift(1, 1) != NoSquare {
		t.Errorf("h8 off-board should be NoSquare")
	}
	if Square(NoSquare).Shift(1, 1) != NoSquare {
		t.Errorf("NoSquare shift should stay NoSquare")
	}
}

func TestSquareFrontRank(t *testing.T) {
	if a2.FrontRank(White) != 2 {
		t.Errorf("a2 front rank white = %d", a2.FrontRank(White))
	}
	if a7.FrontRank(Black) != 2 {
		t.Errorf("a7 front rank black = %d", a7.FrontRank(Black))
	}
}

func TestSquareDistance(t *testing.T) {
	if a1.Distance(h8) != 7 {
		t.Errorf("a1-h8 distance = %d", a1.Distance(h8))
	}
	if e4.Distance(e4) != 0 {
		t.Errorf("e4-e4 distance = %d", e4.Distance(e4))
	}
	if a1.Distance(a8) != 7 {
		t.Errorf("a1-a8 distance = %d", a1.Distance(a8))
	}
}
