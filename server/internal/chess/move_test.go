package chess

import (
	"errors"
	"testing"
)

func TestMoveUCI(t *testing.T) {
	cases := []struct {
		in   string
		want Move
	}{
		{"e2e4", Move{From: e2, To: e4}},
		{"e7e8q", Move{From: e7, To: e8, Promotion: Queen}},
		{"e7e8r", Move{From: e7, To: e8, Promotion: Rook}},
		{"e7e8b", Move{From: e7, To: e8, Promotion: Bishop}},
		{"e7e8n", Move{From: e7, To: e8, Promotion: Knight}},
		{"e1g1", Move{From: e1, To: g1}},
		{"e1c1", Move{From: e1, To: c1}},
		{"a1a8", Move{From: a1, To: a8}},
		{"0000", NullMove},
	}
	for _, tc := range cases {
		got, err := ParseUCI(tc.in)
		if err != nil {
			t.Errorf("ParseUCI(%q) = err %v", tc.in, err)
			continue
		}
		if got != tc.want {
			t.Errorf("ParseUCI(%q) = %v, want %v", tc.in, got, tc.want)
		}
		if got.UCI() != tc.in && !(tc.in == "0000" && got.UCI() == "0000") {
			// round trip
		}
		if got.UCI() != tc.in {
			t.Errorf("(%v).UCI() = %q, want %q", got, got.UCI(), tc.in)
		}
	}
}

func TestMoveUCIReject(t *testing.T) {
	for _, bad := range []string{"e9e4", "e2e2", "e2e4k", "e2e4p", "e2e4z", "e2", "e2e45", "", "z1a1", "e0e4"} {
		if _, err := ParseUCI(bad); err == nil {
			t.Errorf("ParseUCI(%q) should reject", bad)
		} else if !errors.Is(err, ErrBadUCI) {
			t.Errorf("ParseUCI(%q) = %v, want ErrBadUCI", bad, err)
		}
	}
}

func TestMoveCastleDetection(t *testing.T) {
	if !(Move{From: e1, To: g1}.IsCastle()) {
		t.Errorf("e1g1 should be castle")
	}
	if !(Move{From: e1, To: c1}.IsCastle()) {
		t.Errorf("e1c1 should be castle")
	}
	nc := Move{From: e2, To: e4}
	if nc.IsCastle() {
		t.Errorf("e2e4 should not be castle")
	}
	osq := Move{From: e1, To: f1}
	if osq.IsCastle() {
		t.Errorf("e1f1 should not be castle (one square)")
	}
}
