package e2e

import (
	"encoding/json"
	"fmt"
	"sort"
	"testing"
	"time"

	"github.com/termchess/chess/server/internal/protocol"
)

// TestConcurrentMoveBroadcastLatency measures the round-trip latency of move
// broadcasts across several concurrent matches and asserts that the p99 latency
// is below 50 ms on localhost.
func TestConcurrentMoveBroadcastLatency(t *testing.T) {
	hs, srv, st, mgr := newE2EServer(t)
	const nMatches = 6
	const movesPerMatch = 3

	type player struct {
		c     *E2EClient
		match string
		color string
	}
	type pair struct {
		white, black *player
	}
	var pairs []*pair
	for i := 0; i < nMatches; i++ {
		a := dialE2E(t, hs)
		b := dialE2E(t, hs)
		a.auth(fmt.Sprintf("loaduser%d", i*2))
		b.auth(fmt.Sprintf("loaduser%d", i*2+1))
		a.send("queue_join", protocol.QueueJoin{TimeControl: protocol.TimeControl{InitialMS: 60000, IncrementMS: 0}, Rated: boolPtr(true)})
		b.send("queue_join", protocol.QueueJoin{TimeControl: protocol.TimeControl{InitialMS: 60000, IncrementMS: 0}, Rated: boolPtr(true)})
		evA := a.readEventOfType("match_found", 120*time.Second)
		evB := b.readEventOfType("match_found", 120*time.Second)
		var mfA, mfB protocol.MatchFound
		if err := json.Unmarshal(evA.Payload, &mfA); err != nil {
			t.Fatalf("failed to unmarshal match_found: %v", err)
		}
		if err := json.Unmarshal(evB.Payload, &mfB); err != nil {
			t.Fatalf("failed to unmarshal match_found: %v", err)
		}
		if mfA.MatchID != mfB.MatchID {
			t.Fatalf("match id mismatch: %s vs %s", mfA.MatchID, mfB.MatchID)
		}
		var white, black *player
		if mfA.Color == "white" {
			white = &player{c: a, match: mfA.MatchID, color: mfA.Color}
			black = &player{c: b, match: mfB.MatchID, color: mfB.Color}
		} else {
			white = &player{c: b, match: mfB.MatchID, color: mfB.Color}
			black = &player{c: a, match: mfA.MatchID, color: mfA.Color}
		}
		pairs = append(pairs, &pair{white: white, black: black})
	}

	type sample struct{ ms float64 }
	var samples []sample

	moves := []struct {
		moverColor string
		from, to   string
	}{
		{"white", "e2", "e4"},
		{"black", "e7", "e5"},
		{"white", "g1", "f3"},
		{"black", "g8", "f6"},
		{"white", "b1", "c3"},
	}
	for _, mv := range moves[:movesPerMatch] {
		for _, p := range pairs {
			var mover *E2EClient
			if mv.moverColor == "white" {
				mover = p.white.c
			} else {
				mover = p.black.c
			}
			start := time.Now()
			mover.send("make_move", protocol.MakeMove{MatchID: p.white.match, From: mv.from, To: mv.to})
			p.white.c.readEventOfType("board_state_sync", 120*time.Second)
			p.black.c.readEventOfType("board_state_sync", 120*time.Second)
			samples = append(samples, sample{ms: float64(time.Since(start).Nanoseconds()) / 1e6})
		}
	}

	if len(samples) == 0 {
		t.Fatal("no match samples collected")
	}
	sort.Slice(samples, func(i, j int) bool { return samples[i].ms < samples[j].ms })
	idx := (len(samples) - 1) * 99 / 100
	p99 := samples[idx].ms
	t.Logf("concurrent WS move-broadcast: %d samples, p99 = %.2f ms", len(samples), p99)
	if p99 > 50 {
		t.Fatalf("p99 move-broadcast latency %.2f ms exceeds 50 ms", p99)
	}

	for _, p := range pairs {
		p.white.c.close()
		p.black.c.close()
	}
	stop(t, hs, srv, mgr, st)
}
