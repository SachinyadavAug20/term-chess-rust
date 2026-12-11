package ws

import (
	"encoding/json"
	"errors"
	"sync"
	"sync/atomic"
	"time"

	"github.com/gorilla/websocket"
	"github.com/termchess/chess/server/internal/match"
	"github.com/termchess/chess/server/internal/protocol"
)

var errSessionClosed = errors.New("session closed")
var errNotAuthenticated = errors.New("not authenticated")
var errNoMatch = errors.New("no match")

// session is a single websocket connection.
type session struct {
	server *Server
	conn   *websocket.Conn
	send   chan []byte

	userID   match.UserID
	username string
	token    string
	authed   bool
	authedAt time.Time

	match   *match.Match
	matchMu sync.Mutex

	rateLimiter *RateLimiter
	authTimer   *time.Timer

	abandonMu    sync.Mutex
	abandonTimer *time.Timer
	abandonDone  chan struct{}
	abandonWg    sync.WaitGroup

	done     chan struct{}
	doneOnce sync.Once
	closed   atomic.Bool
}

func newSession(s *Server, conn *websocket.Conn) *session {
	sess := &session{
		server:      s,
		conn:        conn,
		send:        make(chan []byte, 256),
		rateLimiter: NewRateLimiter(20, 40),
		done:        make(chan struct{}),
	}
	sess.authTimer = time.AfterFunc(authDeadline, func() {
		if !sess.authed {
			sess.Close()
		}
	})
	return sess
}

func (s *session) readPump() {
	defer s.Close()
	conn := s.conn
	conn.SetReadLimit(maxFrameSize)
	conn.SetReadDeadline(time.Now().Add(pongWait))
	conn.SetPongHandler(func(string) error {
		conn.SetReadDeadline(time.Now().Add(pongWait))
		return nil
	})
	for {
		_, data, err := conn.ReadMessage()
		if err != nil {
			if websocket.IsUnexpectedCloseError(err, websocket.CloseGoingAway, websocket.CloseAbnormalClosure) {
				s.server.logger.Error("websocket read error", "error", err, "user", s.userID)
			}
			return
		}
		conn.SetReadDeadline(time.Now().Add(pongWait))
		s.handleMessage(data)
	}
}

func (s *session) writePump() {
	ticker := time.NewTicker(pingPeriod)
	defer func() {
		ticker.Stop()
		s.Close()
	}()
	for {
		select {
		case msg, ok := <-s.send:
			if !ok {
				s.conn.WriteMessage(websocket.CloseMessage, websocket.FormatCloseMessage(websocket.CloseNormalClosure, ""))
				return
			}
			s.conn.SetWriteDeadline(time.Now().Add(writeWait))
			if err := s.conn.WriteMessage(websocket.TextMessage, msg); err != nil {
				return
			}
		case <-ticker.C:
			s.conn.SetWriteDeadline(time.Now().Add(writeWait))
			if err := s.conn.WriteMessage(websocket.PingMessage, nil); err != nil {
				return
			}
		case <-s.done:
			return
		}
	}
}

// Close shuts down the session and notifies the opponent of a disconnect.
func (s *session) Close() {
	if s.closed.Swap(true) {
		return
	}
	s.doneOnce.Do(func() { close(s.done) })
	s.authTimer.Stop()
	s.cancelAbandonTimer()
	s.conn.Close()
	s.server.unregisterSession(s.userID)
	s.handleDisconnect()
}

func (s *session) handleDisconnect() {
	s.matchMu.Lock()
	m := s.match
	opponent := match.UserID("")
	if m != nil {
		if s.userID == m.WhiteUser() {
			opponent = m.BlackUser()
		} else if s.userID == m.BlackUser() {
			opponent = m.WhiteUser()
		}
		// Leave the match so the opponent is not left dangling; the match
		// itself is abandoned after the grace period by the sweeper/transport.
		s.match = nil
	}
	s.matchMu.Unlock()
	if opponent != "" {
		if osess, ok := s.server.getSession(opponent); ok && !osess.closed.Load() {
			_ = osess.sendEvent("opponent_disconnected", map[string]any{
				"grace_ms": 30000,
				"deadline": time.Now().Add(30 * time.Second).Format(time.RFC3339),
			}, "")
			// Start abandonment timer: if no reconnect within 30s, end the match.
			osess.startAbandonmentTimer(m)
		}
	}
}

func (s *session) startAbandonmentTimer(m *match.Match) {
	// Don't start a timer on a session that is already closed; it will never
	// be cancelled and the timer goroutine would leak.
	if s.closed.Load() {
		return
	}
	s.abandonMu.Lock()
	if s.abandonTimer != nil {
		s.abandonTimer.Stop()
		close(s.abandonDone)
	}
	timer := time.NewTimer(30 * time.Second)
	s.abandonTimer = timer
	done := make(chan struct{})
	s.abandonDone = done
	s.abandonWg.Add(1)
	s.abandonMu.Unlock()
	go func(done chan struct{}) {
		defer s.abandonWg.Done()
		select {
		case <-timer.C:
			s.handleAbandon(m)
		case <-done:
			return
		}
	}(done)
}

func (s *session) cancelAbandonTimer() {
	s.abandonMu.Lock()
	if s.abandonTimer != nil {
		s.abandonTimer.Stop()
		s.abandonTimer = nil
	}
	if s.abandonDone != nil {
		close(s.abandonDone)
		s.abandonDone = nil
	}
	s.abandonMu.Unlock()
	s.abandonWg.Wait()
}

func (s *session) handleAbandon(m *match.Match) {
	s.matchMu.Lock()
	if s.closed.Load() {
		s.matchMu.Unlock()
		return // session closed; nothing to abandon
	}
	s.matchMu.Unlock()
	// The timer owner is still connected while their opponent never
	// reconnected within the grace window, so end the match as abandonment
	// and notify the remaining player.
	ev, err := m.Abort()
	if err != nil {
		return // already ended
	}
	_ = s.sendEvent("game_over", map[string]any{
		"match_id":  m.ID().String(),
		"result":    ev.Status.String(),
		"reason":    ev.Reason.String(),
		"winner":    string(ev.Winner),
		"final_fen": m.FEN(),
		"ended_at":  time.Now().UTC().Format(time.RFC3339),
	}, "")
}

// sendEvent marshals a typed envelope and pushes it to the write pump.
func (s *session) sendEvent(typ string, payload any, id string) error {
	if s.closed.Load() {
		return errSessionClosed
	}
	ts := time.Now().UnixMilli()
	env := protocol.ClientMsg{
		Envelope: protocol.Envelope{V: 1, ID: &id, Type: typ, TS: &ts},
	}
	raw, err := json.Marshal(payload)
	if err != nil {
		return err
	}
	env.Payload = json.RawMessage(raw)
	b, err := env.Encode()
	if err != nil {
		return err
	}
	select {
	case s.send <- b:
		return nil
	case <-s.done:
		return errSessionClosed
	}
}

func (s *session) sendError(code protocol.ErrCode, message, id string) error {
	return s.sendEvent("error", protocol.ErrorEvent{Code: string(code), Message: message, MsgID: id}, id)
}

func (s *session) sendAuthOK(userID match.UserID, token string, id string) error {
	return s.sendEvent("auth_ok", protocol.AuthOk{
		User: protocol.User{
			UserID:   string(userID),
			Username: s.username,
		},
		Token: token,
	}, id)
}

// ReceiveMessage implements match.Colleague: it delivers a chat broadcast
// from the match to this session's websocket client.
func (s *session) ReceiveMessage(from match.UserID, text string) {
	m := s.currentMatch()
	if m == nil {
		return
	}
	mid := m.ID().String()
	_ = s.sendEvent("chat_broadcast", protocol.ChatBroadcast{
		MatchID:  mid,
		UserID:   string(from),
		Username: string(from),
		Text:     text,
		Seq:      m.ChatSeq(),
		TS:       time.Now().UnixMilli(),
	}, "")
}

// ReceiveBoardState implements match.Colleague: it pushes a board_state_sync
// to this session's websocket client.
func (s *session) ReceiveBoardState(bs protocol.BoardStateSync) {
	_ = s.sendEvent("board_state_sync", bs, "")
}

func (s *session) handleMessage(data []byte) {
	msg, err := protocol.DecodeClientMsg(data)
	if msg == nil {
		if err != nil {
			_ = s.sendError(protocol.ErrBadRequest, err.Error(), "")
		}
		return
	}
	if err != nil {
		if perr, ok := err.(*protocol.ProtocolError); ok {
			msgID := ""
			if perr.MsgID != nil {
				msgID = *perr.MsgID
			}
			_ = s.sendError(perr.Code, perr.Message, msgID)
		} else {
			_ = s.sendError(protocol.ErrBadRequest, err.Error(), "")
		}
		return
	}
	id := idStr(msg.ID)

	// Auth gate: only `hello` and `auth` are accepted before authentication.
	if !s.authed && msg.Type != "hello" && msg.Type != "auth" {
		_ = s.sendError(protocol.ErrUnauthorized, "authentication required", id)
		return
	}

	// Global rate limit (20/s, burst 40).
	if !s.rateLimiter.Allow() {
		_ = s.sendError(protocol.ErrRateLimited, "rate limited", id)
		return
	}

	if err := Route(s, msg); err != nil {
		_ = s.sendError(protocol.ErrInternal, err.Error(), id)
		return
	}
}

func (s *session) handleAuth(p protocol.Auth, id string) error {
	var userID match.UserID
	if p.Token != "" {
		uid, err := s.server.store.ValidateSession(p.Token)
		if err != nil {
			_ = s.sendError(protocol.ErrUnauthorized, "expired or tampered token", id)
			return nil
		}
		userID = match.UserID(uid)
	} else {
		uid, _, err := s.server.store.CreateOrGetUser(p.Username)
		if err != nil {
			_ = s.sendError(protocol.ErrInternal, err.Error(), id)
			return nil
		}
		userID = match.UserID(uid)
		if p.Password != "" {
			ok, err := s.server.store.CheckPassword(string(userID), p.Password)
			if err != nil || !ok {
				_ = s.sendError(protocol.ErrBadCredentials, "bad credentials", id)
				return nil
			}
		}
	}
	token, _, err := s.server.store.CreateSession(string(userID))
	if err != nil {
		_ = s.sendError(protocol.ErrInternal, err.Error(), id)
		return nil
	}
	s.userID = userID
	s.username = p.Username
	s.token = token
	s.authed = true
	s.authedAt = time.Now()
	s.authTimer.Stop()
	s.server.registerSession(userID, s)
	_ = s.sendAuthOK(userID, token, id)
	return nil
}

func (s *session) requireAuth() bool {
	if !s.authed {
		_ = s.sendError(protocol.ErrUnauthorized, "authentication required", "")
		return false
	}
	return true
}

func (s *session) currentMatch() *match.Match {
	s.matchMu.Lock()
	defer s.matchMu.Unlock()
	return s.match
}

func (s *session) setMatch(m *match.Match) {
	s.matchMu.Lock()
	defer s.matchMu.Unlock()
	s.match = m
}

var _ = errors.Is
var _ = sync.Mutex{}
