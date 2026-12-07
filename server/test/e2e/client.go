package e2e

import (
	"encoding/json"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	"github.com/gorilla/websocket"
	"github.com/termchess/chess/server/internal/protocol"
)

// E2EClient is a headless websocket client used by the e2e suite.
type E2EClient struct {
	t      *testing.T
	conn   *websocket.Conn
	userID string
}

// dialE2E connects a websocket client to the e2e server.
func dialE2E(t *testing.T, hs *httptest.Server) *E2EClient {
	t.Helper()
	wsURL := strings.Replace(hs.URL, "http://", "ws://", 1) + "/ws"
	conn, _, err := websocket.DefaultDialer.Dial(wsURL, nil)
	if err != nil {
		t.Fatalf("dial: %v", err)
	}
	return &E2EClient{t: t, conn: conn}
}

func (c *E2EClient) close() { _ = c.conn.Close() }

func (c *E2EClient) send(typ string, payload any) {
	c.t.Helper()
	ts := time.Now().UnixMilli()
	env := protocol.ClientMsg{
		Envelope: protocol.Envelope{V: 1, Type: typ, TS: &ts},
	}
	payloadBytes, err := json.Marshal(payload)
	if err != nil {
		c.t.Fatalf("marshal: %v", err)
	}
	env.Payload = payloadBytes
	data, err := env.Encode()
	if err != nil {
		c.t.Fatalf("encode: %v", err)
	}
	if err := c.conn.WriteMessage(websocket.TextMessage, data); err != nil {
		c.t.Fatalf("write %s: %v", typ, err)
	}
}

// readEvent reads the next server event with a single read deadline set to
// timeout in the future. The message is expected to arrive before the deadline
// expires; a gorilla read deadline that expires marks the connection failed,
// so callers must pick a timeout comfortably longer than the expected delay.
func (c *E2EClient) readEvent(timeout time.Duration) protocol.ServerEvent {
	c.t.Helper()
	c.conn.SetReadDeadline(time.Now().Add(timeout))
	defer c.conn.SetReadDeadline(time.Time{})
	_, data, err := c.conn.ReadMessage()
	if err != nil {
		c.t.Fatalf("read: %v", err)
	}
	ev, err := protocol.DecodeServerEvent(data)
	if err != nil {
		c.t.Fatalf("decode: %v", err)
	}
	return *ev
}

// readEventOfType reads events until one of the wanted type arrives or the
// overall timeout expires. A single deadline is used for the whole wait so the
// connection is not killed by repeated expiring per-read deadlines.
func (c *E2EClient) readEventOfType(want string, timeout time.Duration) protocol.ServerEvent {
	c.t.Helper()
	c.conn.SetReadDeadline(time.Now().Add(timeout))
	defer c.conn.SetReadDeadline(time.Time{})
	for {
		_, data, err := c.conn.ReadMessage()
		if err != nil {
			c.t.Fatalf("timed out waiting for %s: %v", want, err)
		}
		ev, err := protocol.DecodeServerEvent(data)
		if err != nil {
			c.t.Fatalf("decode: %v", err)
		}
		if ev.Type == want {
			return *ev
		}
		if ev.Type == "error" {
			c.t.Fatalf("unexpected error while waiting for %s: %+v", want, ev.Payload)
		}
	}
}

// auth performs authentication as username and records the server-assigned
// user id.
func (c *E2EClient) auth(username string) {
	c.t.Helper()
	c.send("auth", protocol.Auth{Username: username, Client: "e2e"})
	ev := c.readEvent(120 * time.Second)
	if ev.Type != "auth_ok" {
		c.t.Fatalf("expected auth_ok, got %s: %+v", ev.Type, ev)
	}
	// auth_ok payload is AuthOk; User.UserID is the server-assigned id.
	var p protocol.AuthOk
	if err := json.Unmarshal(ev.Payload, &p); err != nil {
		c.t.Fatalf("failed to unmarshal auth_ok: %v", err)
	}
	if p.User.UserID != "" {
		c.userID = p.User.UserID
	} else {
		c.userID = username
	}
}
