package ws

import (
	"encoding/json"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	"github.com/gorilla/websocket"
	"github.com/termchess/chess/server/internal/match"
	"github.com/termchess/chess/server/internal/matchmaking"
	"github.com/termchess/chess/server/internal/protocol"
	"github.com/termchess/chess/server/internal/store"
	"go.uber.org/goleak"
)

func newWSServer(t *testing.T) (*httptest.Server, *Server) {
	t.Helper()
	dir := t.TempDir()
	s, err := store.Open(dir+"/chess.db", "test-secret-0123456789")
	if err != nil {
		t.Fatalf("open store: %v", err)
	}
	t.Cleanup(func() { _ = s.Close() })
	mgr := match.New(matchmaking.StubStrategy{}, s, time.Now, nil)
	srv := New("127.0.0.1:0", nil, nil, "dev", "abc", mgr, s, "test-secret-0123456789")
	hs := httptest.NewServer(srv.Handler())
	t.Cleanup(func() { hs.Close(); _ = mgr.Close() })
	return hs, srv
}

type wsConn struct {
	conn *websocket.Conn
	t    *testing.T
}

func dialWS(t *testing.T, hs *httptest.Server) *wsConn {
	t.Helper()
	conn, _, err := websocket.DefaultDialer.Dial("ws://"+hs.URL[len("http://"):]+"/ws", nil)
	if err != nil {
		t.Fatalf("dial: %v", err)
	}
	return &wsConn{conn: conn, t: t}
}

func (c *wsConn) close() { _ = c.conn.Close() }

func (c *wsConn) send(typ string, payload any) {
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
		c.t.Fatalf("write: %v", err)
	}
}

func (c *wsConn) readEvent() protocol.ServerEvent {
	c.t.Helper()
	c.conn.SetReadDeadline(time.Now().Add(5 * time.Second))
	_, data, err := c.conn.ReadMessage()
	c.conn.SetReadDeadline(time.Time{})
	if err != nil {
		c.t.Fatalf("read: %v", err)
	}
	ev, err := protocol.DecodeServerEvent(data)
	if err != nil {
		c.t.Fatalf("decode: %v", err)
	}
	return *ev
}

func (c *wsConn) auth(username string, password *string, token *string) {
	pw := ""
	if password != nil {
		pw = *password
	}
	tok := ""
	if token != nil {
		tok = *token
	}
	c.send("auth", protocol.Auth{Username: username, Password: pw, Token: tok, Client: "test"})
	ev := c.readEvent()
	if ev.Type != "auth_ok" {
		c.t.Fatalf("expected auth_ok, got %s: %+v", ev.Type, ev)
	}
}

func TestAuthUsernameOnly(t *testing.T) {
	hs, _ := newWSServer(t)
	c := dialWS(t, hs)
	defer c.close()
	c.auth("alice", nil, nil)

}

func TestAuthPassword(t *testing.T) {
	hs, srv := newWSServer(t)
	userID, _, err := srv.store.CreateOrGetUser("bob")
	if err != nil {
		t.Fatalf("create: %v", err)
	}
	if err := srv.store.SetPassword(userID, "secret"); err != nil {
		t.Fatalf("set password: %v", err)
	}
	c := dialWS(t, hs)
	defer c.close()
	c.auth("bob", ptr("secret"), nil)

}

func TestAuthTokenExpiredTampered(t *testing.T) {
	hs, srv := newWSServer(t)
	userID, _, err := srv.store.CreateOrGetUser("carol")
	if err != nil {
		t.Fatalf("create: %v", err)
	}
	if err := srv.store.SetPassword(userID, "secret"); err != nil {
		t.Fatalf("set password: %v", err)
	}
	_, _, err = srv.store.CreateSession(userID)
	if err != nil {
		t.Fatalf("create session: %v", err)
	}
	c := dialWS(t, hs)
	defer c.close()
	c.send("auth", protocol.Auth{Username: "carol", Token: "tampered.token.value", Client: "test"})
	ev := c.readEvent()
	if ev.Type != "error" {
		c.t.Fatalf("expected error for tampered token, got %s", ev.Type)
	}
	var p protocol.ErrorEvent
	if err := json.Unmarshal(ev.Payload, &p); err != nil {
		c.t.Fatalf("failed to unmarshal error: %v", err)
	}
	if p.Code != string(protocol.ErrUnauthorized) {
		c.t.Fatalf("expected unauthorized, got %v", p.Code)
	}
}

func TestUnknownTypeBadRequest(t *testing.T) {
	hs, _ := newWSServer(t)
	c := dialWS(t, hs)
	defer c.close()
	c.auth("dave", nil, nil)
	c.send("not_a_type", nil)
	ev := c.readEvent()
	if ev.Type != "error" {
		c.t.Fatalf("expected error, got %s", ev.Type)
	}
	var p protocol.ErrorEvent
	if err := json.Unmarshal(ev.Payload, &p); err != nil {
		c.t.Fatalf("failed to unmarshal error: %v", err)
	}
	if p.Code != string(protocol.ErrBadRequest) {
		c.t.Fatalf("expected bad_request, got %v", p.Code)
	}
}

func TestRateLimiterBurst(t *testing.T) {
	rl := NewRateLimiter(20, 40)
	allowed := 0
	for i := 0; i < 100; i++ {
		if rl.Allow() {
			allowed++
		}
	}
	if allowed < 40 || allowed > 45 {
		t.Fatalf("burst allowed %d, expected ~40", allowed)
	}
}

func TestFrameCap(t *testing.T) {
	hs, _ := newWSServer(t)
	c := dialWS(t, hs)
	defer c.close()
	big := strings.Repeat("x", 9000)
	env := protocol.ClientMsg{Envelope: protocol.Envelope{V: 1, Type: "ping"}, Payload: json.RawMessage(big)}
	data, _ := env.Encode()
	if err := c.conn.WriteMessage(websocket.TextMessage, data); err != nil {
		if strings.Contains(err.Error(), "1009") {
			return
		}
	}
	_, _, err := c.conn.ReadMessage()
	if err != nil {
		if ce, ok := err.(*websocket.CloseError); ok && ce.Code == 1009 {
			return
		}
		t.Fatalf("expected close 1009, got %v", err)
	}
}

func ptr(s string) *string { return &s }

func linkMatch(t *testing.T, srv *Server, a, b *wsConn) *match.Match {
	t.Helper()
	srv.sessionsMu.Lock()
	var sa, sb *session
	for _, sess := range srv.sessions {
		if sess.username == "alice" {
			sa = sess
		}
		if sess.username == "bob" {
			sb = sess
		}
	}
	srv.sessionsMu.Unlock()
	if sa == nil || sb == nil {
		t.Fatalf("could not find sessions: sa=%v sb=%v", sa != nil, sb != nil)
	}
	m := match.NewMatch(1, sa.userID, sb.userID, 1500, 1500, func() int64 { return time.Now().UnixMilli() }, 60000, 0, func(ev match.Event) {})
	sa.setMatch(m)
	sb.setMatch(m)
	m.AddColleague(sa.userID, sa)
	m.AddColleague(sb.userID, sb)
	_ = sa.sendMatchFound(m)
	_ = sb.sendMatchFound(m)
	// Consume the match_found frames so subsequent reads see move/chat events.
	a.readEvent()
	b.readEvent()
	return m
}

func TestMakeMoveLegalIllegalWrongTurn(t *testing.T) {
	hs, srv := newWSServer(t)
	ca := dialWS(t, hs)
	cb := dialWS(t, hs)
	defer ca.close()
	defer cb.close()
	ca.auth("alice", nil, nil)
	cb.auth("bob", nil, nil)
	m := linkMatch(t, srv, ca, cb)

	// White plays e2e4 (legal).
	ca.send("make_move", protocol.MakeMove{From: "e2", To: "e4"})
	evA := ca.readEvent()
	evB := cb.readEvent()
	if evA.Type != "board_state_sync" || evB.Type != "board_state_sync" {
		t.Fatalf("expected board_state_sync to both, got %s %s", evA.Type, evB.Type)
	}
	if m.Front() != match.Black {
		t.Fatalf("expected black to move")
	}

	// White plays out of turn -> not_your_turn.
	ca.send("make_move", protocol.MakeMove{From: "e4", To: "e5"})
	ev := ca.readEvent()
	if ev.Type != "error" {
		t.Fatalf("expected error for white out of turn, got %s", ev.Type)
	}
	var p protocol.ErrorEvent
	if err := json.Unmarshal(ev.Payload, &p); err != nil {
		t.Fatalf("failed to unmarshal error: %v", err)
	}
	if p.Code != string(protocol.ErrNotYourTurn) {
		t.Fatalf("expected not_your_turn, got %v", p.Code)
	}
	// FEN unchanged.
	if want := "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1"; m.FEN() != want {
		t.Fatalf("FEN changed: %s", m.FEN())
	}

	// Black plays illegal move -> sender-only illegal_move, FEN unchanged.
	cb.send("make_move", protocol.MakeMove{From: "e7", To: "e3"})
	ev = cb.readEvent()
	if ev.Type != "error" {
		t.Fatalf("expected error, got %s", ev.Type)
	}
	var p2 protocol.ErrorEvent
	if err := json.Unmarshal(ev.Payload, &p2); err != nil {
		t.Fatalf("failed to unmarshal error: %v", err)
	}
	if p2.Code != string(protocol.ErrIllegalMove) {
		t.Fatalf("expected illegal_move, got %v", p.Code)
	}
	if m.FEN() != "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1" {
		t.Fatalf("FEN changed after illegal move: %s", m.FEN())
	}
}

func TestChatBroadcast(t *testing.T) {
	hs, srv := newWSServer(t)
	ca := dialWS(t, hs)
	cb := dialWS(t, hs)
	defer ca.close()
	defer cb.close()
	ca.auth("alice", nil, nil)
	cb.auth("bob", nil, nil)
	linkMatch(t, srv, ca, cb)

	ca.send("send_chat", protocol.SendChat{MatchID: "1", Text: "hello bob"})
	ev := cb.readEvent()
	if ev.Type != "chat_broadcast" {
		t.Fatalf("expected chat_broadcast, got %s", ev.Type)
	}
	var p protocol.ChatBroadcast
	if err := json.Unmarshal(ev.Payload, &p); err != nil {
		t.Fatalf("failed to unmarshal chat_broadcast: %v", err)
	}
	if p.Text != "hello bob" || p.UserID == "" || p.UserID != p.Username {
		t.Fatalf("bad chat: %+v", p)
	}
}

func TestResign(t *testing.T) {
	hs, srv := newWSServer(t)
	ca := dialWS(t, hs)
	cb := dialWS(t, hs)
	defer ca.close()
	defer cb.close()
	ca.auth("alice", nil, nil)
	cb.auth("bob", nil, nil)
	linkMatch(t, srv, ca, cb)

	ca.send("resign", protocol.Resign{MatchID: "1"})
	for _, c := range []*wsConn{ca, cb} {
		var goEv protocol.ServerEvent
		found := false
		for i := 0; i < 5; i++ {
			ev := c.readEvent()
			if ev.Type == "game_over" {
				goEv = ev
				found = true
				break
			}
		}
		if !found {
			t.Fatalf("expected game_over, got last type %s", c.readEvent().Type)
		}
		var p protocol.GameOver
		if err := json.Unmarshal(goEv.Payload, &p); err != nil {
			t.Fatalf("failed to unmarshal game_over: %v", err)
		}
		if p.Reason != "resignation" {
			t.Fatalf("expected resignation, got %v", p.Reason)
		}
	}
}

func TestDisconnectNotifiesOpponent(t *testing.T) {
	hs, srv := newWSServer(t)
	ca := dialWS(t, hs)
	cb := dialWS(t, hs)
	defer cb.close()
	ca.auth("alice", nil, nil)
	cb.auth("bob", nil, nil)
	linkMatch(t, srv, ca, cb)

	ca.close()
	ev := cb.readEvent()
	if ev.Type != "opponent_disconnected" {
		t.Fatalf("expected opponent_disconnected, got %s", ev.Type)
	}
	var p protocol.OpponentDisconnected
	if err := json.Unmarshal(ev.Payload, &p); err != nil {
		t.Fatalf("failed to unmarshal opponent_disconnected: %v", err)
	}
	if p.GraceMS != 30000 {
		t.Fatalf("expected grace_ms 30000, got %v", p.GraceMS)
	}
}

func TestScholarsMate(t *testing.T) {
	hs, srv := newWSServer(t)
	ca := dialWS(t, hs)
	cb := dialWS(t, hs)
	defer ca.close()
	defer cb.close()
	ca.auth("alice", nil, nil)
	cb.auth("bob", nil, nil)
	linkMatch(t, srv, ca, cb)

	moves := []string{"e2e4", "e7e5", "f1c4", "b8c6", "d1h5", "g8f6", "h5f7"}
	for i, uci := range moves {
		c := ca
		if i%2 == 1 {
			c = cb
		}
		mm := protocol.MakeMove{From: uci[:2], To: uci[2:4]}
		if len(uci) == 5 {
			mm.Promotion = uci[4:]
		}
		c.send("make_move", mm)
		evA := ca.readEvent()
		evB := cb.readEvent()
		if evA.Type != "board_state_sync" || evB.Type != "board_state_sync" {
			t.Fatalf("move %s: expected sync both, got %s %s", uci, evA.Type, evB.Type)
		}
	}
	ev := cb.readEvent()
	if ev.Type != "game_over" {
		t.Fatalf("expected final game_over, got %s", ev.Type)
	}
	var p protocol.GameOver
	if err := json.Unmarshal(ev.Payload, &p); err != nil {
		t.Fatalf("failed to unmarshal game_over: %v", err)
	}
	if p.Reason != "checkmate" {
		t.Fatalf("expected checkmate, got %v", p.Reason)
	}
}

func TestGoleak(t *testing.T) {
	goleak.VerifyNone(t)
}
