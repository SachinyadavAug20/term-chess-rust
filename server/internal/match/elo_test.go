package match

import (
	"testing"
)

func TestKFactorTiers(t *testing.T) {
	cases := []struct {
		rating int
		k      int
	}{
		{100, 40}, {1199, 40}, {1200, 32}, {1999, 32}, {2000, 16}, {2500, 16},
	}
	for _, tc := range cases {
		if got := KFactor(tc.rating); got != tc.k {
			t.Errorf("KFactor(%d) = %d, want %d", tc.rating, got, tc.k)
		}
	}
}

func TestEloTable(t *testing.T) {
	// 20-case table: ratingA, ratingB, scoreA, expect newA, newB.
	// Same K-tier pairs keep deltaA+deltaB == 0; draws are symmetric; floor 100.
	cases := []struct {
		a, b   int
		score  float64
		wa, wb int
	}{
		{1000, 1000, 1, 1020, 980},
		{1000, 1000, 0.5, 1000, 1000},
		{1000, 1000, 0, 980, 1020},
		{1200, 1200, 1, 1216, 1184},
		{1999, 1999, 1, 2015, 1983},
		{2000, 2000, 1, 2008, 1992},
		{2500, 2500, 1, 2508, 2492},
		{1000, 1200, 1, 1030, 1170},
		{1200, 1000, 1, 1210, 990},
		{1000, 1200, 0.5, 1010, 1190},
		{2000, 1000, 1, 2000, 1000},
		{1000, 2000, 1, 1032, 1968},
		{400, 400, 1, 420, 380},
		{100, 1000, 0, 100, 1000},
		{1500, 1500, 0.5, 1500, 1500},
		{1500, 1500, 0, 1484, 1516},
		{1300, 1300, 1, 1316, 1284},
		{2100, 2100, 1, 2108, 2092},
		{1400, 1600, 0.5, 1408, 1592},
	}
	for i, tc := range cases {
		wa, wb := EloUpdate(tc.a, tc.b, tc.score)
		if wa != tc.wa || wb != tc.wb {
			t.Errorf("case %d: EloUpdate(%d,%d,%.1f) = (%d,%d), want (%d,%d)",
				i, tc.a, tc.b, tc.score, wa, wb, tc.wa, tc.wb)
		}
		if wa+wb < tc.a+tc.b-2 || wa+wb > tc.a+tc.b+2 {
			t.Errorf("case %d: rating sum drifted too far: %d+%d=%d", i, wa, wb, wa+wb)
		}
		// deltaA+deltaB in {-1,0,1}.
		da := wa - tc.a
		db := wb - tc.b
		if da+db < -1 || da+db > 1 {
			t.Errorf("case %d: delta sum %d not in {-1,0,1}", i, da+db)
		}
		if tc.score == 0.5 && da != -db {
			t.Errorf("case %d: draw not symmetric: %d vs %d", i, da, db)
		}
		if wa < 100 || wb < 100 {
			t.Errorf("case %d: floor violated: %d,%d", i, wa, wb)
		}
	}
}

func TestEloFloor(t *testing.T) {
	// A result that would drop below 100 is clamped to 100.
	wa, wb := EloUpdate(100, 100, 1)
	if wa != 120 || wb != 100 {
		t.Errorf("floor case = (%d,%d), want (120,100)", wa, wb)
	}
	wa, wb = EloUpdate(100, 1000, 0)
	if wa != 100 || wb != 1000 {
		t.Errorf("floor case = (%d,%d), want (100,1000)", wa, wb)
	}
	// Floor clamping can break zero-sum; that is allowed by design.
}

func TestEloDrawSymmetry(t *testing.T) {
	pa, pb := EloUpdate(1400, 1600, 0.5)
	// higher rated loses what lower gains in a draw.
	if pa-1400 != -(pb - 1600) {
		t.Errorf("draw not symmetric: %d vs %d", pa-1400, pb-1600)
	}
}

func TestEloExpectedInRange(t *testing.T) {
	if e := expectedScore(1000, 2000); e < 0 || e > 1 {
		t.Errorf("expected score out of range: %f", e)
	}
	if e := expectedScore(1000, 1000); e != 0.5 {
		t.Errorf("equal ratings expected = %f, want 0.5", e)
	}
}
