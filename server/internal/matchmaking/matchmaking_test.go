package matchmaking

import (
	"reflect"
	"testing"
	"time"
)

func mustTime(t *testing.T, d time.Duration) time.Time { t.Helper(); return time.Now().Add(-d) }

func TestToleranceFor(t *testing.T) {
	cases := []struct {
		wait float64
		want int
	}{
		{0, 100},
		{5, 150},
		{30, 400},
		{70, 800},
		{-1, 100},
		{100, 800},
		{71, 800},
	}
	for _, c := range cases {
		if got := ToleranceFor(c.wait); got != c.want {
			t.Errorf("ToleranceFor(%v) = %d, want %d", c.wait, got, c.want)
		}
	}
}

func TestScoreBasedNeverMixesRatedAndUnrated(t *testing.T) {
	now := time.Now()
	pool := []Ticket{
		{UserID: "a", Rating: 1500, Rated: true, EnqueuedAt: now},
		{UserID: "b", Rating: 1500, Rated: false, EnqueuedAt: now},
	}
	ma, mb, ok := ScoreBasedMatching{}.FindMatch(pool)
	_ = ma
	_ = mb
	if ok {
		t.Errorf("rated and unrated should never match")
	}
}

func TestScoreBasedNeverMixesTimeControls(t *testing.T) {
	now := time.Now()
	pool := []Ticket{
		{UserID: "a", Rating: 1500, Rated: true, TimeControl: TimeControl{60000, 0}, EnqueuedAt: now},
		{UserID: "b", Rating: 1500, Rated: true, TimeControl: TimeControl{180000, 0}, EnqueuedAt: now},
	}
	ma, mb, ok := ScoreBasedMatching{}.FindMatch(pool)
	_ = ma
	_ = mb
	if ok {
		t.Errorf("different time controls should never match")
	}
}

func TestScoreBasedToleranceBands(t *testing.T) {
	s := ScoreBasedMatching{}
	cases := []struct {
		wait  time.Duration
		delta int
		want  bool
	}{
		{0, 50, true},
		{0, 150, false},
		{31 * time.Second, 300, true},
		{31 * time.Second, 450, false},
		{71 * time.Second, 750, true},
		{71 * time.Second, 850, false},
	}
	for _, c := range cases {
		base := mustTime(t, c.wait)
		pool := []Ticket{
			{UserID: "a", Rating: 1500, Rated: true, EnqueuedAt: base},
			{UserID: "b", Rating: 1500 + c.delta, Rated: true, EnqueuedAt: base},
		}
		_, _, ok := s.FindMatch(pool)
		if ok != c.want {
			t.Errorf("wait=%v delta=%d: got match=%v, want %v", c.wait, c.delta, ok, c.want)
		}
	}
}

func TestScoreBasedPicksSmallestDelta(t *testing.T) {
	base := mustTime(t, 0)
	pool := []Ticket{
		{UserID: "a", Rating: 1500, Rated: true, EnqueuedAt: base},
		{UserID: "b", Rating: 1600, Rated: true, EnqueuedAt: base},
		{UserID: "c", Rating: 1510, Rated: true, EnqueuedAt: base},
	}
	a, b, ok := ScoreBasedMatching{}.FindMatch(pool)
	if !ok {
		t.Fatal("expected a match")
	}
	ids := map[string]bool{a.UserID: true, b.UserID: true}
	if !ids["a"] || !ids["c"] {
		t.Errorf("expected smallest delta pair (a,c), got %s,%s", a.UserID, b.UserID)
	}
}

func TestScoreBasedTieBreakEarliestEnqueue(t *testing.T) {
	s := ScoreBasedMatching{}
	now := time.Now()
	// A: 1000 @ now-10s (earliest), B: 1050 @ now-1s, C: 1100 @ now-5s
	// (A,B) delta 50 minEnq now-10s; (B,C) delta 50 minEnq now-5s -> (A,B) wins
	pool := []Ticket{
		{UserID: "a", Rating: 1000, Rated: true, EnqueuedAt: now.Add(-10 * time.Second)},
		{UserID: "b", Rating: 1050, Rated: true, EnqueuedAt: now.Add(-1 * time.Second)},
		{UserID: "c", Rating: 1100, Rated: true, EnqueuedAt: now.Add(-5 * time.Second)},
	}
	ma, mb, ok := s.FindMatch(pool)
	if !ok {
		t.Fatal("expected a match")
	}
	if ma.UserID != "a" || mb.UserID != "b" {
		t.Errorf("earliest-enqueue tie-break: got %s,%s want a,b", ma.UserID, mb.UserID)
	}
}

func TestScoreBasedPure(t *testing.T) {
	base := mustTime(t, 0)
	pool := []Ticket{
		{UserID: "a", Rating: 1500, Rated: true, EnqueuedAt: base},
		{UserID: "b", Rating: 1510, Rated: true, EnqueuedAt: base},
		{UserID: "c", Rating: 2000, Rated: true, EnqueuedAt: base},
	}
	before := append([]Ticket(nil), pool...)
	_, _, _ = ScoreBasedMatching{}.FindMatch(pool)
	if !reflect.DeepEqual(pool, before) {
		t.Errorf("FindMatch mutated the input pool: %v vs %v", pool, before)
	}
}

func TestFriendCodeRoutesByCode(t *testing.T) {
	base := mustTime(t, 0)
	pool := []Ticket{
		{UserID: "a", Rating: 1500, RoomCode: "ABC123", EnqueuedAt: base},
		{UserID: "b", Rating: 2000, RoomCode: "ABC123", EnqueuedAt: base},
		{UserID: "c", Rating: 1500, RoomCode: "XYZ999", EnqueuedAt: base},
	}
	s := FriendCodeMatching{}
	ma, mb, ok := s.FindMatch(pool)
	if !ok {
		t.Fatal("expected friend-code match")
	}
	ids := map[string]bool{ma.UserID: true, mb.UserID: true}
	if !ids["a"] || !ids["b"] {
		t.Errorf("expected a,b paired by code ABC123, got %s,%s", ma.UserID, mb.UserID)
	}
}

func TestFriendCodeIgnoresTicketsWithoutCode(t *testing.T) {
	base := mustTime(t, 0)
	pool := []Ticket{
		{UserID: "a", Rating: 1500, EnqueuedAt: base},
		{UserID: "b", Rating: 1510, EnqueuedAt: base},
	}
	ma, mb, ok := FriendCodeMatching{}.FindMatch(pool)
	_ = ma
	_ = mb
	if ok {
		t.Errorf("tickets without a room code should not match")
	}
}

func TestFriendCodeEarliestEnqueued(t *testing.T) {
	now := time.Now()
	pool := []Ticket{
		{UserID: "b", Rating: 1500, RoomCode: "AAA", EnqueuedAt: now.Add(-1 * time.Second)},
		{UserID: "a", Rating: 1500, RoomCode: "AAA", EnqueuedAt: now.Add(-10 * time.Second)},
	}
	ma, mb, ok := FriendCodeMatching{}.FindMatch(pool)
	if !ok || ma.UserID != "a" || mb.UserID != "b" {
		t.Errorf("expected earliest-enqueued first: got %s,%s", ma.UserID, mb.UserID)
	}
}
