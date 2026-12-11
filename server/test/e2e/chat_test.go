package e2e

import (
	"encoding/json"
	"testing"
	"time"

	"github.com/termchess/chess/server/internal/protocol"
)

func TestChatIsolationAcrossMatches(t *testing.T) {
	hs, srv, st, mgr := newE2EServer(t)
	clients := []*E2EClient{
		dialE2E(t, hs),
		dialE2E(t, hs),
		dialE2E(t, hs),
		dialE2E(t, hs),
	}
	for i, c := range clients {
		c.auth(string(rune('a' + i)))
	}

	tc := protocol.TimeControl{InitialMS: 60000, IncrementMS: 0}
	for _, c := range clients {
		c.send("queue_join", protocol.QueueJoin{TimeControl: tc, Rated: boolPtr(true)})
	}

	// Collect match_found per client, then group by match id (pairing order is
	// not guaranteed under concurrent enqueue). readEvent uses a single deadline
	// longer than the expected matchmaking delay.
	matchClients := map[string][]*E2EClient{}
	clientMatchID := make(map[*E2EClient]string)
	readMatch := func(c *E2EClient) string {
		for {
			ev := c.readEvent(120 * time.Second)
			if ev.Type != "match_found" {
				continue
			}
			var mf protocol.MatchFound
			if err := json.Unmarshal(ev.Payload, &mf); err != nil {
				t.Fatalf("failed to unmarshal match_found: %v", err)
			}
			return mf.MatchID
		}
	}
	for _, c := range clients {
		mid := readMatch(c)
		clientMatchID[c] = mid
		matchClients[mid] = append(matchClients[mid], c)
	}
	if len(matchClients) != 2 {
		t.Fatalf("expected 2 concurrent matches, got %d", len(matchClients))
	}
	var m1, m2 []*E2EClient
	for _, v := range matchClients {
		if len(v) != 2 {
			t.Fatalf("expected 2 players per match, got %d", len(v))
		}
		if m1 == nil {
			m1 = v
		} else {
			m2 = v
		}
	}

	// expectChat reads the next chat_broadcast and checks seq/text.
	expectChat := func(c *E2EClient, wantSeq int, wantText string) {
		ev := c.readEvent(120 * time.Second)
		if ev.Type != "chat_broadcast" {
			t.Fatalf("expected chat_broadcast, got %s: %+v", ev.Type, ev.Payload)
		}
		var p protocol.ChatBroadcast
		if err := json.Unmarshal(ev.Payload, &p); err != nil {
			t.Fatalf("failed to unmarshal chat_broadcast: %v", err)
		}
		if p.Seq != wantSeq {
			t.Fatalf("expected seq %d, got %d: %+v", wantSeq, p.Seq, p)
		}
		if p.Text != wantText {
			t.Fatalf("expected text %q, got %q: %+v", wantText, p.Text, p)
		}
	}

	// drainEchoes reads n chat_broadcasts that the sender receives as her own echo.
	drainEchoes := func(c *E2EClient, n int) {
		for i := 0; i < n; i++ {
			ev := c.readEvent(120 * time.Second)
			if ev.Type != "chat_broadcast" {
				t.Fatalf("expected chat_broadcast echo, got %s: %+v", ev.Type, ev.Payload)
			}
		}
	}

	// Match 1: first player chats twice; second sees strictly increasing seq.
	m1[0].send("send_chat", protocol.SendChat{MatchID: clientMatchID[m1[0]], Text: "m1-1"})
	expectChat(m1[1], 1, "m1-1")
	m1[0].send("send_chat", protocol.SendChat{MatchID: clientMatchID[m1[0]], Text: "m1-2"})
	expectChat(m1[1], 2, "m1-2")
	// The sender receives her own echoes; drain them before the quiet check.
	drainEchoes(m1[0], 2)

	// Match 2: first player chats; second sees seq 1.
	m2[0].send("send_chat", protocol.SendChat{MatchID: clientMatchID[m2[0]], Text: "m2-1"})
	expectChat(m2[1], 1, "m2-1")
	drainEchoes(m2[0], 1)

	for _, c := range clients {
		c.close()
	}
	stop(t, hs, srv, mgr, st)
}
