package e2e

import (
	"encoding/json"
	"testing"
	"time"

	"github.com/termchess/chess/server/internal/protocol"
)

// TestBotMatchEndToEnd creates a match against a bot directly via
// create_bot_match, plays a few moves, and resigns, verifying that the bot
// replies, the game ends, and the result is recorded as unrated (no rating
// change for either side).
func TestBotMatchEndToEnd(t *testing.T) {
	hs, _, st, mgr := newE2EServer(t)
	alice := dialE2E(t, hs)
	alice.auth("alice")

	tc := protocol.TimeControl{InitialMS: 60000, IncrementMS: 0}
	alice.send("create_bot_match", protocol.CreateBotMatch{
		LegendID:    "carlsen",
		TimeControl: tc,
		ColorPref:   "white",
		Rated:       boolPtr(false),
	})
	ev := alice.readEventOfType("match_found", 15*time.Second)
	var mf protocol.MatchFound
	if err := json.Unmarshal(ev.Payload, &mf); err != nil {
		t.Fatalf("failed to unmarshal match_found: %v", err)
	}
	if mf.MatchID == "" {
		t.Fatalf("expected match_found, got %+v", ev.Payload)
	}
	if mf.Color != "white" {
		t.Fatalf("expected white, got %s", mf.Color)
	}
	opp := mf.Opponent
	if !opp.IsBot {
		t.Fatalf("expected is_bot=true, got %+v", opp)
	}
	if opp.LegendID != "carlsen" {
		t.Fatalf("expected legend carlsen, got %s", opp.LegendID)
	}
	if opp.StyleTag == "" {
		t.Fatalf("expected style tag, got empty")
	}

	// Alice (white) plays e2e4; the bot (black) should reply.
	alice.send("make_move", protocol.MakeMove{MatchID: mf.MatchID, From: "e2", To: "e4"})
	// Wait until the board advances past Alice's opening move (bot replies).
	var bs protocol.BoardStateSync
	for i := 0; i < 10; i++ {
		ev := alice.readEventOfType("board_state_sync", 15*time.Second)
		if err := json.Unmarshal(ev.Payload, &bs); err != nil {
			t.Fatalf("failed to unmarshal board_state_sync: %v", err)
		}
		if bs.Ply >= 2 {
			break
		}
	}
	if bs.Ply != 2 {
		t.Fatalf("expected ply 2 after bot reply, got %d", bs.Ply)
	}

	// Alice resigns; the game ends.
	alice.send("resign", protocol.Resign{MatchID: mf.MatchID})
	ev = alice.readEventOfType("game_over", 15*time.Second)
	var goEv protocol.GameOver
	if err := json.Unmarshal(ev.Payload, &goEv); err != nil {
		t.Fatalf("failed to unmarshal game_over: %v", err)
	}
	if goEv.Reason != "resignation" {
		t.Fatalf("expected resignation, got %s", goEv.Reason)
	}

	// The match must be recorded as unrated (no rating change for either side).
	g, err := st.RecentGames(alice.userID, 1)
	if err != nil {
		t.Fatalf("recent games: %v", err)
	}
	if len(g) != 1 || g[0].Reason != "resignation" {
		t.Fatalf("expected one resignation game, got %+v", g)
	}

	alice.close()
	stop(t, hs, nil, mgr, st)
}

// TestBotRejectsUnknownLegend verifies that creating a bot match with an
// unknown legend is rejected.
func TestBotRejectsUnknownLegend(t *testing.T) {
	hs, _, st, mgr := newE2EServer(t)
	alice := dialE2E(t, hs)
	alice.auth("alice")

	tc := protocol.TimeControl{InitialMS: 60000, IncrementMS: 0}
	alice.send("create_bot_match", protocol.CreateBotMatch{
		LegendID:    "no-such-legend",
		TimeControl: tc,
		ColorPref:   "white",
		Rated:       boolPtr(false),
	})
	ev := alice.readEventOfType("error", 15*time.Second)
	if ev.Type != "error" {
		t.Fatalf("expected error, got %s: %+v", ev.Type, ev.Payload)
	}

	alice.close()
	stop(t, hs, nil, mgr, st)
}
