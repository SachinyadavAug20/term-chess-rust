package e2e

import (
	"encoding/json"
	"testing"
	"time"

	"github.com/termchess/chess/server/internal/protocol"
)

func TestDisconnectReconnectWithinGrace(t *testing.T) {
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
	matchID := pA.MatchID
	aliceID := pA.You.UserID // server-assigned id for alice (ca)

	var whiteClient, blackClient *E2EClient
	if pA.Color == "white" {
		whiteClient, blackClient = ca, cb
	} else {
		whiteClient, blackClient = cb, ca
	}

	// Play one move so there is board state and clocks to resume.
	whiteClient.send("make_move", protocol.MakeMove{MatchID: matchID, From: "e2", To: "e4"})
	ca.readEventOfType("board_state_sync", 120*time.Second)
	cb.readEventOfType("board_state_sync", 120*time.Second)

	// Alice disconnects: bob must see opponent_disconnected.
	ca.close()
	ev := cb.readEventOfType("opponent_disconnected", 120*time.Second)
	var od protocol.OpponentDisconnected
	if err := json.Unmarshal(ev.Payload, &od); err != nil {
		t.Fatalf("failed to unmarshal opponent_disconnected: %v", err)
	}
	if od.GraceS != 30 {
		t.Fatalf("expected 30s grace, got %+v", ev.Payload)
	}

	// Alice reconnects within the grace window and resumes the match.
	ca = dialE2E(t, hs)
	ca.auth("alice")
	if pA.Color == "white" {
		whiteClient = ca
	} else {
		blackClient = ca
	}
	ca.send("resume_match", protocol.ResumeMatch{MatchID: matchID})
	// Resuming client gets the current board state backfilled.
	ev = ca.readEventOfType("board_state_sync", 120*time.Second)
	var bs protocol.BoardStateSync
	if err := json.Unmarshal(ev.Payload, &bs); err != nil {
		t.Fatalf("failed to unmarshal board_state_sync: %v", err)
	}
	if bs.MatchID != matchID || bs.Ply != 1 || bs.Fen == "" {
		t.Fatalf("expected backfilled board state, got %+v", bs)
	}
	if bs.WhiteMS <= 0 || bs.BlackMS <= 0 {
		t.Fatalf("expected clocks present on resume, got white_ms=%d black_ms=%d", bs.WhiteMS, bs.BlackMS)
	}
	// Opponent is notified of the reconnection.
	ev = cb.readEventOfType("opponent_reconnected", 120*time.Second)
	var or protocol.OpponentReconnected
	if err := json.Unmarshal(ev.Payload, &or); err != nil {
		t.Fatalf("failed to unmarshal opponent_reconnected: %v", err)
	}
	if or.UserID != aliceID {
		t.Fatalf("expected opponent_reconnected for %s, got %+v", aliceID, ev.Payload)
	}

	// Game continues after resume: black's clock is now active and a legal
	// reply is accepted.
	blackClient.send("make_move", protocol.MakeMove{MatchID: matchID, From: "e7", To: "e5"})
	ev = cb.readEventOfType("board_state_sync", 120*time.Second)
	var bsB protocol.BoardStateSync
	if err := json.Unmarshal(ev.Payload, &bsB); err != nil {
		t.Fatalf("failed to unmarshal board_state_sync: %v", err)
	}
	ev = ca.readEventOfType("board_state_sync", 120*time.Second)
	var bsA protocol.BoardStateSync
	if err := json.Unmarshal(ev.Payload, &bsA); err != nil {
		t.Fatalf("failed to unmarshal board_state_sync: %v", err)
	}
	if bsA.Ply != 2 || bsB.Ply != 2 || bsA.Fen != bsB.Fen {
		t.Fatalf("game did not resume correctly: %s/%d vs %s/%d", bsA.Fen, bsA.Ply, bsB.Fen, bsB.Ply)
	}

	ca.close()
	cb.close()
	stop(t, hs, srv, mgr, st)
}
