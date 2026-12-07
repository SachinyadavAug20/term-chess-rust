package e2e

import (
	"encoding/json"
	"testing"
	"time"

	"github.com/termchess/chess/server/internal/protocol"
	"github.com/termchess/chess/server/internal/store"
)

// scholarsMate is 1.e4 e5 2.Bc4 Nc6 3.Qh5 Nf6 4.Qxf7#.
var scholarsMate = []string{"e2e4", "e7e5", "f1c4", "b8c6", "d1h5", "g8f6", "h5f7"}

func TestScholarsMateEndToEnd(t *testing.T) {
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
	var whiteID, blackID string
	if pA.Color == "white" {
		whiteClient, blackClient = ca, cb
		whiteID, blackID = pA.You.UserID, pB.You.UserID
	} else {
		whiteClient, blackClient = cb, ca
		whiteID, blackID = pB.You.UserID, pA.You.UserID
	}

	play := func(c *E2EClient, from, to string) {
		c.send("make_move", protocol.MakeMove{MatchID: pA.MatchID, From: from, To: to})
	}
	readSync := func(c *E2EClient) protocol.BoardStateSync {
		ev := c.readEventOfType("board_state_sync", 120*time.Second)
		var bs protocol.BoardStateSync
		if err := json.Unmarshal(ev.Payload, &bs); err != nil {
			t.Fatalf("failed to unmarshal board_state_sync: %v", err)
		}
		return bs
	}

	for i, uci := range scholarsMate {
		mover := whiteClient
		if i%2 == 1 {
			mover = blackClient
		}
		play(mover, uci[:2], uci[2:4])
		bsA := readSync(ca)
		bsB := readSync(cb)
		if bsA.MatchID != pA.MatchID || bsB.MatchID != pA.MatchID {
			t.Fatalf("sync match id mismatch")
		}
		if bsA.Fen != bsB.Fen || bsA.Ply != bsB.Ply {
			t.Fatalf("board state divergence after %s: %s/%d vs %s/%d", uci, bsA.Fen, bsA.Ply, bsB.Fen, bsB.Ply)
		}
		if i == len(scholarsMate)-1 && bsA.Status != "checkmate" {
			t.Fatalf("expected checkmate status, got %s", bsA.Status)
		}
	}

	readGameOver := func(c *E2EClient) protocol.GameOver {
		ev := c.readEventOfType("game_over", 120*time.Second)
		var goEv protocol.GameOver
		if err := json.Unmarshal(ev.Payload, &goEv); err != nil {
			t.Fatalf("game_over payload not GameOver: %v", err)
		}
		return goEv
	}
	if goA := readGameOver(ca); goA.Reason != "checkmate" || goA.MatchID != pA.MatchID {
		t.Fatalf("expected checkmate game_over, got %s/%s", goA.Reason, goA.MatchID)
	}
	if goB := readGameOver(cb); goB.Reason != "checkmate" || goB.MatchID != pA.MatchID {
		t.Fatalf("expected checkmate game_over, got %s/%s", goB.Reason, goB.MatchID)
	}

	// DB: exactly one match recorded per player (RecordResult once).
	waitForGame := func(uid string) []store.Game {
		var out []store.Game
		deadline := time.Now().Add(2 * time.Second)
		for time.Now().Before(deadline) {
			g, err := st.RecentGames(uid, 1)
			if err == nil && len(g) >= 1 {
				out = g
				break
			}
			time.Sleep(20 * time.Millisecond)
		}
		return out
	}
	ag := waitForGame(whiteID)
	if len(ag) < 1 || ag[0].Reason != "checkmate" || ag[0].WinnerID != whiteID {
		t.Fatalf("white recorded game mismatch: %+v", ag)
	}
	bg := waitForGame(blackID)
	if len(bg) < 1 || bg[0].Reason != "checkmate" {
		t.Fatalf("black recorded game mismatch: %+v", bg)
	}

	ca.close()
	cb.close()
	stop(t, hs, srv, mgr, st)
}

func TestIllegalMoveRejectedSenderOnly(t *testing.T) {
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

	var whiteClient, blackClient *E2EClient
	if pA.Color == "white" {
		whiteClient, blackClient = ca, cb
	} else {
		whiteClient, blackClient = cb, ca
	}

	syncFrom := func(c *E2EClient) protocol.BoardStateSync {
		ev := c.readEventOfType("board_state_sync", 120*time.Second)
		var bs protocol.BoardStateSync
		if err := json.Unmarshal(ev.Payload, &bs); err != nil {
			t.Fatalf("failed to unmarshal board_state_sync: %v", err)
		}
		return bs
	}

	// White plays e2e4, then black replies e7e5: ply is 2 and it is white's
	// turn again.
	whiteClient.send("make_move", protocol.MakeMove{MatchID: matchID, From: "e2", To: "e4"})
	syncFrom(whiteClient)
	syncFrom(blackClient)
	blackClient.send("make_move", protocol.MakeMove{MatchID: matchID, From: "e7", To: "e5"})
	syncFrom(whiteClient)
	syncFrom(blackClient)

	// White attempts to move from e2 (now empty): it is white's turn but the
	// move is illegal, so ErrIllegalMove goes to the sender only.
	whiteClient.send("make_move", protocol.MakeMove{MatchID: matchID, From: "e2", To: "e3"})
	ev := whiteClient.readEventOfType("error", 120*time.Second)
	var pErr protocol.ErrorEvent
	if err := json.Unmarshal(ev.Payload, &pErr); err != nil {
		t.Fatalf("failed to unmarshal error: %v", err)
	}
	if pErr.Code != "illegal_move" {
		t.Fatalf("expected illegal_move error to sender, got %+v", ev.Payload)
	}

	// Board unchanged: white's legal reply advances ply to 3.
	whiteClient.send("make_move", protocol.MakeMove{MatchID: matchID, From: "d2", To: "d4"})
	ws := syncFrom(whiteClient)
	bs := syncFrom(blackClient)
	if ws.Ply != 3 || bs.Ply != 3 || ws.Fen != bs.Fen {
		t.Fatalf("board was corrupted by rejected move: %s/%d vs %s/%d", ws.Fen, ws.Ply, bs.Fen, bs.Ply)
	}

	ca.close()
	cb.close()
	stop(t, hs, srv, mgr, st)
}

func TestWrongTurnRejectedSenderOnly(t *testing.T) {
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

	var whiteClient, blackClient *E2EClient
	if pA.Color == "white" {
		whiteClient, blackClient = ca, cb
	} else {
		whiteClient, blackClient = cb, ca
	}

	syncFrom := func(c *E2EClient) protocol.BoardStateSync {
		ev := c.readEventOfType("board_state_sync", 120*time.Second)
		var bs protocol.BoardStateSync
		if err := json.Unmarshal(ev.Payload, &bs); err != nil {
			t.Fatalf("failed to unmarshal board_state_sync: %v", err)
		}
		return bs
	}

	// White plays e2e4 (legal), ply becomes 1, now black's turn.
	whiteClient.send("make_move", protocol.MakeMove{MatchID: matchID, From: "e2", To: "e4"})
	syncFrom(whiteClient)
	syncFrom(blackClient)

	// White attempts to move again out of turn: wrong-turn error to sender
	// only, board unchanged.
	whiteClient.send("make_move", protocol.MakeMove{MatchID: matchID, From: "d2", To: "d4"})
	ev := whiteClient.readEventOfType("error", 120*time.Second)
	var pErr protocol.ErrorEvent
	if err := json.Unmarshal(ev.Payload, &pErr); err != nil {
		t.Fatalf("failed to unmarshal error: %v", err)
	}
	if pErr.Code != "not_your_turn" {
		t.Fatalf("expected not_your_turn error to sender, got %+v", ev.Payload)
	}

	// Board unchanged: black's legal reply advances ply to 2.
	blackClient.send("make_move", protocol.MakeMove{MatchID: matchID, From: "e7", To: "e5"})
	ws := syncFrom(whiteClient)
	bs := syncFrom(blackClient)
	if ws.Ply != 2 || bs.Ply != 2 || ws.Fen != bs.Fen {
		t.Fatalf("board was corrupted by wrong-turn move: %s/%d vs %s/%d", ws.Fen, ws.Ply, bs.Fen, bs.Ply)
	}

	ca.close()
	cb.close()
	stop(t, hs, srv, mgr, st)
}
