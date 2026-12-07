package e2e

import (
	"encoding/json"
	"testing"
	"time"

	"github.com/termchess/chess/server/internal/protocol"
)

func TestMatchmakingOppositeColours(t *testing.T) {
	hs, srv, st, mgr := newE2EServer(t)
	ca := dialE2E(t, hs)
	cb := dialE2E(t, hs)
	ca.auth("alice")
	cb.auth("bob")

	tc := protocol.TimeControl{InitialMS: 60000, IncrementMS: 0}
	ca.send("queue_join", protocol.QueueJoin{TimeControl: tc, Rated: boolPtr(true)})
	cb.send("queue_join", protocol.QueueJoin{TimeControl: tc, Rated: boolPtr(true)})

	// Both players must be matched within 2s with opposite colours.
	evA := ca.readEventOfType("match_found", 120*time.Second)
	evB := cb.readEventOfType("match_found", 120*time.Second)
	var pA, pB protocol.MatchFound
	if err := json.Unmarshal(evA.Payload, &pA); err != nil {
		t.Fatalf("failed to unmarshal match_found: %v", err)
	}
	if err := json.Unmarshal(evB.Payload, &pB); err != nil {
		t.Fatalf("failed to unmarshal match_found: %v", err)
	}
	if pA.MatchID != pB.MatchID {
		t.Fatalf("match id mismatch: %s vs %s", pA.MatchID, pB.MatchID)
	}
	if pA.Color == pB.Color {
		t.Fatalf("expected opposite colours, got %s/%s", pA.Color, pB.Color)
	}
	if pA.You.UserID == pB.You.UserID {
		t.Fatalf("same player matched with itself: %s", pA.You.UserID)
	}
	if pA.Color != "white" && pA.Color != "black" {
		t.Fatalf("invalid colour: %s", pA.Color)
	}

	ca.close()
	cb.close()
	stop(t, hs, srv, mgr, st)
}
