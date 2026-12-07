package e2e

import (
	"encoding/json"
	"testing"
	"time"

	"github.com/termchess/chess/server/internal/protocol"
)

func TestAbandonmentAfterGraceExpiry(t *testing.T) {
	hs, srv, st, mgr := newE2EServer(t)
	ca := dialE2E(t, hs)
	cb := dialE2E(t, hs)
	ca.auth("alice")
	cb.auth("bob")

	tc := protocol.TimeControl{InitialMS: 60000, IncrementMS: 0}
	ca.send("queue_join", protocol.QueueJoin{TimeControl: tc, Rated: boolPtr(true)})
	cb.send("queue_join", protocol.QueueJoin{TimeControl: tc, Rated: boolPtr(true)})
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
		t.Fatalf("match id mismatch")
	}

	var whiteClient, blackClient *E2EClient
	var blackID string
	if pA.Color == "white" {
		whiteClient, blackClient = ca, cb
		blackID = pB.You.UserID
	} else {
		whiteClient, blackClient = cb, ca
		blackID = pA.You.UserID
	}

	// White disconnects and never reconnects.
	whiteClient.close()

	// Black observes the disconnect and the start of the grace window.
	_ = blackClient.readEventOfType("opponent_disconnected", 120*time.Second)

	// After the 30s grace window expires, black gets game_over{abandonment}.
	ev := blackClient.readEventOfType("game_over", 90*time.Second)
	var goEv protocol.GameOver
	if err := json.Unmarshal(ev.Payload, &goEv); err != nil {
		t.Fatalf("failed to unmarshal game_over: %v", err)
	}
	if goEv.Reason != "abandonment" {
		t.Fatalf("expected abandonment reason, got %s: %+v", goEv.Reason, goEv)
	}
	if goEv.MatchID != pA.MatchID {
		t.Fatalf("game_over match id mismatch: %s vs %s", goEv.MatchID, pA.MatchID)
	}

	// DB: exactly one abandonment result persisted (RecordResult once).
	g, err := st.RecentGames(blackID, 1)
	if err != nil {
		t.Fatalf("recent games black: %v", err)
	}
	if len(g) != 1 || g[0].Reason != "abandonment" {
		t.Fatalf("expected exactly one abandonment game for black, got %+v", g)
	}

	ca.close()
	cb.close()
	stop(t, hs, srv, mgr, st)
}
