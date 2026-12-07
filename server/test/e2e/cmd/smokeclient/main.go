// Command smokeclient is a headless two-client WebSocket smoke runner for
// termchess chessd. It authenticates two players, matches them over
// score-based matchmaking, plays one legal move, exchanges chat, and
// resigns — verifying the full WS round trip against a live server.
package main

import (
	"encoding/json"
	"flag"
	"fmt"
	"log"
	"os"
	"strings"
	"time"

	"github.com/gorilla/websocket"
	"github.com/termchess/chess/server/internal/protocol"
)

func boolPtr(b bool) *bool { return &b }

type smokeClient struct {
	conn   *websocket.Conn
	userID string
}

func (c *smokeClient) send(typ string, payload any) {
	ts := time.Now().UnixMilli()
	env := protocol.ClientMsg{
		Envelope: protocol.Envelope{V: 1, Type: typ, TS: &ts},
	}
	payloadBytes, err := json.Marshal(payload)
	if err != nil {
		log.Fatalf("marshal: %v", err)
	}
	env.Payload = payloadBytes
	data, err := env.Encode()
	if err != nil {
		log.Fatalf("encode %s: %v", typ, err)
	}
	if err := c.conn.WriteMessage(websocket.TextMessage, data); err != nil {
		log.Fatalf("write %s: %v", typ, err)
	}
}

func (c *smokeClient) readEvent(timeout time.Duration) protocol.ServerEvent {
	c.conn.SetReadDeadline(time.Now().Add(timeout))
	defer c.conn.SetReadDeadline(time.Time{})
	_, data, err := c.conn.ReadMessage()
	if err != nil {
		log.Fatalf("read: %v", err)
	}
	ev, err := protocol.DecodeServerEvent(data)
	if err != nil {
		log.Fatalf("decode: %v", err)
	}
	return *ev
}

func (c *smokeClient) readEventOfType(want string, timeout time.Duration) protocol.ServerEvent {
	c.conn.SetReadDeadline(time.Now().Add(timeout))
	defer c.conn.SetReadDeadline(time.Time{})
	for {
		_, data, err := c.conn.ReadMessage()
		if err != nil {
			log.Fatalf("timed out waiting for %s: %v", want, err)
		}
		ev, err := protocol.DecodeServerEvent(data)
		if err != nil {
			log.Fatalf("decode: %v", err)
		}
		if ev.Type == want {
			return *ev
		}
		if ev.Type == "error" {
			log.Fatalf("unexpected error while waiting for %s: %+v", want, ev.Payload)
		}
	}
}

func (c *smokeClient) auth(username string) {
	c.send("auth", protocol.Auth{
		Username: username,
		Client:   "smokeclient",
	})
	ev := c.readEvent(30 * time.Second)
	if ev.Type != "auth_ok" {
		log.Fatalf("expected auth_ok, got %s: %+v", ev.Type, ev)
	}
	// auth_ok payload is AuthOk; User.UserID is the server-assigned id.
	var p protocol.AuthOk
	if err := json.Unmarshal(ev.Payload, &p); err != nil {
		log.Fatalf("failed to unmarshal auth_ok: %v", err)
	}
	if p.User.UserID != "" {
		c.userID = p.User.UserID
	} else {
		c.userID = username
	}
}

func normalizeWSURL(raw string) string {
	if !strings.Contains(raw, "://") {
		raw = "ws://" + raw
	}
	if !strings.HasSuffix(raw, "/ws") {
		raw = strings.TrimSuffix(raw, "/") + "/ws"
	}
	return raw
}

func main() {
	server := flag.String("server", "ws://127.0.0.1:8080/ws", "WebSocket server URL")
	pairs := flag.Int("pairs", 1, "number of two-client matches to run")
	flag.Parse()

	wsURL := normalizeWSURL(*server)

	tc := protocol.TimeControl{InitialMS: 60000, IncrementMS: 0}

	for pair := 0; pair < *pairs; pair++ {
		log.Printf("smoke pair %d/%d connecting to %s", pair+1, *pairs, wsURL)

		a, _, err := websocket.DefaultDialer.Dial(wsURL, nil)
		if err != nil {
			log.Fatalf("dial a: %v", err)
		}
		b, _, err := websocket.DefaultDialer.Dial(wsURL, nil)
		if err != nil {
			log.Fatalf("dial b: %v", err)
		}
		ca := &smokeClient{conn: a}
		cb := &smokeClient{conn: b}

		ca.auth("smoke-alice")
		cb.auth("smoke-bob")

		ca.send("queue_join", protocol.QueueJoin{TimeControl: tc, Rated: boolPtr(true)})
		cb.send("queue_join", protocol.QueueJoin{TimeControl: tc, Rated: boolPtr(true)})

		evA := ca.readEventOfType("match_found", 30*time.Second)
		evB := cb.readEventOfType("match_found", 30*time.Second)
		var pA, pB protocol.MatchFound
		if err := json.Unmarshal(evA.Payload, &pA); err != nil {
			log.Fatalf("failed to unmarshal match_found: %v", err)
		}
		if err := json.Unmarshal(evB.Payload, &pB); err != nil {
			log.Fatalf("failed to unmarshal match_found: %v", err)
		}
		if pA.MatchID != pB.MatchID {
			log.Fatalf("match id mismatch: %s vs %s", pA.MatchID, pB.MatchID)
		}
		if pA.Color == pB.Color {
			log.Fatalf("expected opposite colours, got %s/%s", pA.Color, pB.Color)
		}

		var whiteClient, blackClient *smokeClient
		if pA.Color == "white" {
			whiteClient, blackClient = ca, cb
		} else {
			whiteClient, blackClient = cb, ca
		}

		// White plays e2e4, black replies e7e5.
		whiteClient.send("make_move", protocol.MakeMove{MatchID: pA.MatchID, From: "e2", To: "e4"})
		ca.readEventOfType("board_state_sync", 30*time.Second)
		cb.readEventOfType("board_state_sync", 30*time.Second)

		blackClient.send("make_move", protocol.MakeMove{MatchID: pA.MatchID, From: "e7", To: "e5"})
		ca.readEventOfType("board_state_sync", 30*time.Second)
		cb.readEventOfType("board_state_sync", 30*time.Second)

		// Chat.
		ca.send("send_chat", protocol.SendChat{MatchID: pA.MatchID, Text: "gl hf"})
		cb.readEventOfType("chat_broadcast", 30*time.Second)

		// Resign (black resigns).
		blackClient.send("resign", protocol.Resign{MatchID: pA.MatchID})
		ca.readEventOfType("game_over", 30*time.Second)
		cb.readEventOfType("game_over", 30*time.Second)

		ca.conn.Close()
		cb.conn.Close()
		log.Printf("smoke pair %d/%d complete", pair+1, *pairs)
	}

	fmt.Println("smoke ok")
	os.Exit(0)
}
