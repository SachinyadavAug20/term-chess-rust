package match

import (
	"fmt"
	"sync"
	"sync/atomic"
	"testing"
)

type fakeClock struct {
	v int64
}

func (f *fakeClock) now() int64 { return f.v }

func newTestMatch() *Match {
	clk := &fakeClock{v: 100000}
	m := NewMatch(1, "alice", "bob", 1500, 1500, clk.now, 60000, 0, nil)
	_ = clk
	return m
}

func TestMatchApplyMoveAndTurn(t *testing.T) {
	m := newTestMatch()
	if m.Front() != White {
		t.Errorf("initial front = %v, want White", m.Front())
	}
	if _, err := m.ApplyMove("bob", "e7e5", "m1"); err != ErrNotYourTurn {
		t.Errorf("black out of turn: got %v, want ErrNotYourTurn", err)
	}
	if _, err := m.ApplyMove("alice", "e2e4", "m1"); err != nil {
		t.Fatalf("white e2e4: %v", err)
	}
	if m.Front() != Black {
		t.Errorf("front after white = %v, want Black", m.Front())
	}
	if _, err := m.ApplyMove("bob", "e7e5", "m2"); err != nil {
		t.Fatalf("black e7e5: %v", err)
	}
	if m.Front() != White {
		t.Errorf("front after black = %v, want White", m.Front())
	}
	hist := m.History()
	if len(hist) != 2 {
		t.Errorf("history = %d, want 2", len(hist))
	}
	if hist[0].SAN != "e4" || hist[0].UCI != "e2e4" {
		t.Errorf("first history = %+v", hist[0])
	}
	if hist[1].SAN != "e5" || hist[1].UCI != "e7e5" {
		t.Errorf("second history = %+v", hist[1])
	}
	if hist[0].Ply != 1 || hist[1].Ply != 2 {
		t.Errorf("ply = %d,%d", hist[0].Ply, hist[1].Ply)
	}
	if hist[0].MsSpent != 0 {
		t.Errorf("first msSpent = %d, want 0", hist[0].MsSpent)
	}
}

func TestMatchWrongUserNoMutation(t *testing.T) {
	m := newTestMatch()
	before := m.FEN()
	if _, err := m.ApplyMove("bob", "e7e5", "x1"); err != ErrNotYourTurn {
		t.Errorf("expected ErrNotYourTurn, got %v", err)
	}
	if m.FEN() != before {
		t.Errorf("FEN changed on out-of-turn move")
	}
	if _, err := m.ApplyMove("carol", "e2e4", "x2"); err != ErrUnknownUser {
		t.Errorf("expected ErrUnknownUser, got %v", err)
	}
	if m.FEN() != before {
		t.Errorf("FEN changed on unknown user")
	}
}

func TestMatchIllegalMove(t *testing.T) {
	m := newTestMatch()
	if _, err := m.ApplyMove("alice", "e2e4", "i1"); err != nil {
		t.Fatalf("white e2e4: %v", err)
	}
	if _, err := m.ApplyMove("bob", "e7e3", "i2"); err != ErrIllegalMove {
		t.Errorf("expected ErrIllegalMove, got %v", err)
	}
	if _, err := m.ApplyMove("alice", "d1h5", "i3"); err != ErrNotYourTurn {
		t.Errorf("expected ErrNotYourTurn, got %v", err)
	}
}

func TestMatchResignIdempotent(t *testing.T) {
	m := newTestMatch()
	e1, err := m.Resign("alice", "r1")
	if err != nil {
		t.Fatalf("resign: %v", err)
	}
	if m.status != StatusResigned {
		t.Errorf("status = %v, want Resigned", m.status)
	}
	if m.winner != "bob" {
		t.Errorf("winner = %s, want bob", m.winner)
	}
	if m.reason != ReasonResignation {
		t.Errorf("reason = %v, want Resignation", m.reason)
	}
	e2, err := m.Resign("alice", "r1")
	if err != nil {
		t.Fatalf("repeat resign: %v", err)
	}
	if e2.MsgID != e1.MsgID || e2.Winner != e1.Winner {
		t.Errorf("repeat resign did not replay cached event")
	}
}

func TestMatchResignAfterGameOver(t *testing.T) {
	m := newTestMatch()
	moves := []struct{ u, mv string }{
		{"alice", "e2e4"}, {"bob", "e7e5"}, {"alice", "f1c4"}, {"bob", "b8c6"},
		{"alice", "d1h5"}, {"bob", "g8f6"}, {"alice", "h5f7"},
	}
	for i, mv := range moves {
		if _, err := m.ApplyMove(mv.u, mv.mv, fmt.Sprintf("m%d", i)); err != nil {
			t.Fatalf("move %s: %v", mv.mv, err)
		}
	}
	if m.status != StatusCheckmate {
		t.Errorf("status = %v, want Checkmate", m.status)
	}
	if m.winner != "alice" {
		t.Errorf("winner = %s, want alice", m.winner)
	}
	if _, err := m.Resign("bob", "r2"); err != ErrGameOver {
		t.Errorf("expected ErrGameOver, got %v", err)
	}
}

func TestMatchTimeout(t *testing.T) {
	m := newTestMatch()
	_ = m
	// Clock timeout behavior is covered in clock_test.go (IsTimeout at 0).
}

func TestMatchIdempotency(t *testing.T) {
	m := newTestMatch()
	e1, err := m.ApplyMove("alice", "e2e4", "id1")
	if err != nil {
		t.Fatalf("first apply: %v", err)
	}
	e2, err := m.ApplyMove("alice", "e2e4", "id1")
	if err != nil {
		t.Fatalf("repeat apply: %v", err)
	}
	if e2.MsgID != e1.MsgID || e2.Type != e1.Type {
		t.Errorf("idempotency did not replay cached event")
	}
	if len(m.History()) != 1 {
		t.Errorf("history = %d, want 1 (no re-apply)", len(m.History()))
	}
	if m.Front() != Black {
		t.Errorf("front = %v, want Black (no double rotate)", m.Front())
	}
}

func TestMatchApplyMoveStress100Goroutine(t *testing.T) {
	m := newTestMatch()
	moves := []string{"e2e4", "e7e5", "g1f3", "b8c6", "f1c4", "g8f6", "d1h5", "a7a6"}
	var idx int64
	var success int64
	var wg sync.WaitGroup
	for g := 0; g < 100; g++ {
		wg.Add(1)
		user := "alice"
		if g%2 == 1 {
			user = "bob"
		}
		go func(u string) {
			defer wg.Done()
			attempts := 0
			for attempts < 300 {
				i := int(atomic.AddInt64(&idx, 1) - 1)
				if i >= len(moves) {
					return
				}
				_, err := m.ApplyMove(u, moves[i], fmt.Sprintf("s-%d-%d", g, i))
				if err == nil {
					atomic.AddInt64(&success, 1)
				}
				attempts++
			}
		}(user)
	}
	wg.Wait()
	hist := m.History()
	if int64(len(hist)) != success {
		t.Errorf("history %d != successful applies %d", len(hist), success)
	}
}
