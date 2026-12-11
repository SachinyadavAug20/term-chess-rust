package ws

import (
	"encoding/json"
	"fmt"
	"time"

	"github.com/termchess/chess/server/internal/bot"
	"github.com/termchess/chess/server/internal/match"
	"github.com/termchess/chess/server/internal/matchmaking"
	"github.com/termchess/chess/server/internal/protocol"
)

// idStr dereferences a *string, returning "" if nil.
func idStr(id *string) string {
	if id == nil {
		return ""
	}
	return *id
}

// Route dispatches a decoded client message to the appropriate handler.
func Route(s *session, msg *protocol.ClientMsg) error {
	id := idStr(msg.ID)
	switch msg.Type {
	case "hello":
		return s.handleHello(msg)
	case "auth":
		var p protocol.Auth
		if err := json.Unmarshal(msg.Payload, &p); err != nil {
			return s.sendError(protocol.ErrBadRequest, err.Error(), id)
		}
		return s.handleAuth(p, id)
	case "queue_join":
		return s.handleQueueJoin(msg)
	case "create_bot_match":
		return s.handleCreateBotMatch(msg)
	case "create_friend_room":
		return s.handleCreateFriendRoom(msg)
	case "join_friend_room":
		return s.handleJoinFriendRoom(msg)
	case "make_move":
		return s.handleMakeMove(msg)
	case "send_chat":
		return s.handleSendChat(msg)
	case "draw_offer":
		return s.handleDrawOffer(msg)
	case "draw_respond":
		return s.handleDrawRespond(msg)
	case "resign":
		return s.handleResign(msg)
	case "queue_leave":
		return s.handleQueueLeave()
	case "resume_match":
		return s.handleResumeMatch(msg)
	case "ping":
		return s.sendEvent("pong", protocol.Pong{}, id)
	default:
		return s.sendError(protocol.ErrBadRequest, "unknown message type", id)
	}
}

// handleHello performs the client handshake: assigns a user profile
// (creating one if needed) and sends welcome/auth_ok.
func (s *session) handleHello(msg *protocol.ClientMsg) error {
	var p protocol.Hello
	if err := json.Unmarshal(msg.Payload, &p); err != nil {
		return s.sendError(protocol.ErrBadRequest, err.Error(), idStr(msg.ID))
	}
	handle := p.Handle
	if handle == "" {
		handle = s.username
	}
	if handle == "" {
		handle = "player"
	}
	// Create or get user by handle.
	userID, _, err := s.server.store.CreateOrGetUser(handle)
	if err != nil {
		return s.sendError(protocol.ErrInternal, err.Error(), idStr(msg.ID))
	}
	token, _, err := s.server.store.CreateSession(userID)
	if err != nil {
		return s.sendError(protocol.ErrInternal, err.Error(), idStr(msg.ID))
	}
	s.userID = match.UserID(userID)
	s.username = handle
	s.token = token
	s.authed = true
	s.authedAt = time.Now()
	s.authTimer.Stop()
	s.server.registerSession(s.userID, s)

	// Get rating from store.
	rating, err := s.server.store.GetRating(userID)
	if err != nil {
		rating = 1200
	}

	// Send welcome first, then auth_ok.
	if err := s.sendEvent("welcome", protocol.Welcome{
		UserID: userID,
		Handle: handle,
		Rating: rating,
	}, idStr(msg.ID)); err != nil {
		return err
	}
	return s.sendAuthOK(s.userID, token, idStr(msg.ID))
}

func (s *session) handleQueueJoin(msg *protocol.ClientMsg) error {
	if !s.requireAuth() {
		return nil
	}
	var p protocol.QueueJoin
	if err := json.Unmarshal(msg.Payload, &p); err != nil {
		return s.sendError(protocol.ErrBadRequest, err.Error(), idStr(msg.ID))
	}
	rated := false
	if p.Rated != nil {
		rated = *p.Rated
	}
	allowBotFallback := false
	if p.AllowBotFallback != nil {
		allowBotFallback = *p.AllowBotFallback
	}
	tc := matchmaking.TimeControl{InitialMS: p.TimeControl.InitialMS, IncrementMS: p.TimeControl.IncrementMS}
	matchObj, err := s.server.manager.Enqueue(s.userID, tc, rated, 1500, allowBotFallback)
	if err != nil {
		return s.sendError(protocol.ErrInternal, err.Error(), idStr(msg.ID))
	}
	if matchObj != nil {
		// A match was formed: notify both players with their respective colours.
		if err := s.sendMatchFound(matchObj); err != nil {
			return err
		}
		return s.notifyOpponentMatchFound(matchObj)
	}
	// No match yet: broadcast queue status so the client can show a wait timer.
	stats := s.server.manager.Stats()
	return s.sendEvent("queue_status", protocol.QueueStatus{
		WaitingCount: stats.QueuedPlayers,
		ElapsedS:     0,
	}, idStr(msg.ID))
}

// notifyOpponentMatchFound delivers match_found to the waiting opponent's
// session (if still connected) and registers it as a chat colleague.
func (s *session) notifyOpponentMatchFound(m *match.Match) error {
	opponent := match.UserID("")
	if s.userID == m.WhiteUser() {
		opponent = m.BlackUser()
	} else {
		opponent = m.WhiteUser()
	}
	osess, ok := s.server.getSession(opponent)
	if !ok || osess.closed.Load() {
		return nil
	}
	osess.setMatch(m)
	m.AddColleague(opponent, osess)
	color := "white"
	if opponent == m.BlackUser() {
		color = "black"
	}
	wr, br := m.Ratings()
	youRating, oppRating := wr, br
	if opponent == m.BlackUser() {
		youRating, oppRating = br, wr
	}
	wms, bms := m.ClockMs()
	return osess.sendEvent("match_found", protocol.MatchFound{
		MatchID:     m.ID().String(),
		Rated:       true,
		Color:       color,
		You:         protocol.User{UserID: string(opponent), Username: osess.username, Rating: youRating, GamesPlayed: 0},
		Opponent:    protocol.User{UserID: string(s.userID), Username: s.username, Rating: oppRating, GamesPlayed: 0},
		TimeControl: protocol.TimeControl{InitialMS: 60000, IncrementMS: 0},
		FEN:         m.FEN(),
		WhiteMS:     int(wms),
		BlackMS:     int(bms),
		StartedAt:   time.Now().Format(time.RFC3339),
	}, "")
}

func (s *session) handleCreateBotMatch(msg *protocol.ClientMsg) error {
	if !s.requireAuth() {
		return nil
	}
	var p protocol.CreateBotMatch
	if err := json.Unmarshal(msg.Payload, &p); err != nil {
		return s.sendError(protocol.ErrBadRequest, err.Error(), idStr(msg.ID))
	}
	tc := matchmaking.TimeControl{InitialMS: p.TimeControl.InitialMS, IncrementMS: p.TimeControl.IncrementMS}
	rated := false
	if p.Rated != nil {
		rated = *p.Rated
	}
	legend := bot.ByID(p.LegendID)
	if legend == nil {
		return s.sendError(protocol.ErrMatchNotFound, "unknown legend", idStr(msg.ID))
	}
	scaled := legend.ScaleForRating(1500)
	botID := match.UserID("bot:" + p.LegendID)
	// Ensure the bot user exists in the store so the FK constraint on
	// matches.white_id/black_id is satisfied.
	botUserID, _, err := s.server.store.CreateOrGetUser(string(botID))
	if err != nil {
		return s.sendError(protocol.ErrInternal, err.Error(), idStr(msg.ID))
	}
	botDBID := match.UserID(botUserID)
	var whiteUID, blackUID, botUID match.UserID
	var botColor match.Color
	var humanColor string
	if p.ColorPref == "black" {
		// Human plays black; bot plays white.
		whiteUID, blackUID = botDBID, s.userID
		botUID = botDBID
		botColor = match.White
		humanColor = "black"
	} else {
		// Human plays white; bot plays black.
		whiteUID, blackUID = s.userID, botDBID
		botUID = botDBID
		botColor = match.Black
		humanColor = "white"
	}
	bc := bot.NewBotColleague(botDBID, botColor, scaled)
	matchObj, err := s.server.manager.CreateBotMatch(whiteUID, blackUID, botUID, botColor, bc, tc, rated)
	if err != nil {
		return s.sendError(protocol.ErrInternal, err.Error(), idStr(msg.ID))
	}
	bc.SetMatch(matchObj)
	matchObj.AddColleague(s.userID, s)
	s.setMatch(matchObj)
	return s.sendEvent("match_found", protocol.MatchFound{
		MatchID: matchObj.ID().String(),
		Rated:   rated,
		Color:   humanColor,
		You:     protocol.User{UserID: string(s.userID), Username: s.username, Rating: 1500, GamesPlayed: 0},
		Opponent: protocol.User{
			UserID:      string(botID),
			Username:    legend.Name,
			Rating:      1500,
			GamesPlayed: 0,
			IsBot:       true,
			LegendID:    legend.ID,
			StyleTag:    legend.Tag,
		},
		TimeControl: protocol.TimeControl{InitialMS: tc.InitialMS, IncrementMS: tc.IncrementMS},
		StartedAt:   time.Now().Format(time.RFC3339),
	}, "")
}
func (s *session) handleCreateFriendRoom(msg *protocol.ClientMsg) error {
	if !s.requireAuth() {
		return nil
	}
	var p protocol.CreateFriendRoom
	if err := json.Unmarshal(msg.Payload, &p); err != nil {
		return s.sendError(protocol.ErrBadRequest, err.Error(), idStr(msg.ID))
	}
	rated := false
	if p.Rated != nil {
		rated = *p.Rated
	}
	tc := matchmaking.TimeControl{InitialMS: p.TimeControl.InitialMS, IncrementMS: p.TimeControl.IncrementMS}
	code, err := s.server.manager.CreateFriendRoom(s.userID, tc, rated, p.ColorPref)
	if err != nil {
		return s.sendError(protocol.ErrInternal, err.Error(), idStr(msg.ID))
	}
	return s.sendEvent("friend_room_created", protocol.RoomCreated{
		Code:        code,
		ExpiresAt:   time.Now().Add(15 * time.Minute).Format(time.RFC3339),
		ShareText:   fmt.Sprintf("Join my room: %s", code),
		TimeControl: p.TimeControl,
	}, idStr(msg.ID))
}

func (s *session) handleJoinFriendRoom(msg *protocol.ClientMsg) error {
	if !s.requireAuth() {
		return nil
	}
	var p protocol.JoinFriendRoom
	if err := json.Unmarshal(msg.Payload, &p); err != nil {
		return s.sendError(protocol.ErrBadRequest, err.Error(), idStr(msg.ID))
	}
	matchObj, err := s.server.manager.JoinFriendRoom(p.Code, s.userID)
	if err != nil {
		return s.sendError(protocol.ErrInternal, err.Error(), idStr(msg.ID))
	}
	return s.sendMatchFound(matchObj)
}

func (s *session) sendMatchFound(m *match.Match) error {
	s.setMatch(m)
	m.AddColleague(s.userID, s)
	opponent := match.UserID("")
	if s.userID == m.WhiteUser() {
		opponent = m.BlackUser()
	} else {
		opponent = m.WhiteUser()
	}
	color := "white"
	if s.userID == m.BlackUser() {
		color = "black"
	}
	wr, br := m.Ratings()
	wms, bms := m.ClockMs()
	return s.sendEvent("match_found", protocol.MatchFound{
		MatchID:     m.ID().String(),
		Rated:       true,
		Color:       color,
		You:         protocol.User{UserID: string(s.userID), Username: s.username, Rating: wr, GamesPlayed: 0},
		Opponent:    protocol.User{UserID: string(opponent), Username: "", Rating: br, GamesPlayed: 0},
		TimeControl: protocol.TimeControl{InitialMS: 60000, IncrementMS: 0},
		FEN:         m.FEN(),
		WhiteMS:     int(wms),
		BlackMS:     int(bms),
		StartedAt:   time.Now().Format(time.RFC3339),
	}, "")
}

func (s *session) handleMakeMove(msg *protocol.ClientMsg) error {
	if !s.requireAuth() {
		return nil
	}
	var p protocol.MakeMove
	if err := json.Unmarshal(msg.Payload, &p); err != nil {
		return s.sendError(protocol.ErrBadRequest, err.Error(), idStr(msg.ID))
	}
	m := s.currentMatch()
	if m == nil {
		return s.sendError(protocol.ErrMatchNotFound, "no active match", idStr(msg.ID))
	}
	uci := p.From + p.To
	if p.Promotion != "" {
		uci += p.Promotion
	}
	ev, err := m.ApplyMove(string(s.userID), uci, idStr(msg.ID))
	if err != nil {
		switch err {
		case match.ErrNotYourTurn:
			return s.sendError(protocol.ErrNotYourTurn, "not your turn", idStr(msg.ID))
		case match.ErrIllegalMove:
			// sender-only illegal move, FEN unchanged
			return s.sendError(protocol.ErrIllegalMove, "illegal move", idStr(msg.ID))
		case match.ErrGameOver:
			return s.sendError(protocol.ErrMatchOver, "game over", idStr(msg.ID))
		default:
			return s.sendError(protocol.ErrBadRequest, err.Error(), idStr(msg.ID))
		}
	}
	// Legal move: broadcast board_state_sync to both players.
	bs := boardStateSync(m, ev)
	_ = s.broadcastSync(bs)
	if ev.Status != match.StatusInProgress {
		s.endGame(m, ev)
	}
	return nil
}

func (s *session) handleSendChat(msg *protocol.ClientMsg) error {
	if !s.requireAuth() {
		return nil
	}
	var p protocol.SendChat
	if err := json.Unmarshal(msg.Payload, &p); err != nil {
		return s.sendError(protocol.ErrBadRequest, err.Error(), idStr(msg.ID))
	}
	m := s.currentMatch()
	if m == nil {
		return s.sendError(protocol.ErrMatchNotFound, "no active match", idStr(msg.ID))
	}
	m.SendMessage(s.userID, p.Text)
	return nil
}

func (s *session) handleResign(msg *protocol.ClientMsg) error {
	if !s.requireAuth() {
		return nil
	}
	var p protocol.Resign
	if err := json.Unmarshal(msg.Payload, &p); err != nil {
		return s.sendError(protocol.ErrBadRequest, err.Error(), idStr(msg.ID))
	}
	m := s.currentMatch()
	if m == nil {
		return s.sendError(protocol.ErrMatchNotFound, "no active match", idStr(msg.ID))
	}
	ev, err := m.Resign(string(s.userID), idStr(msg.ID))
	if err != nil {
		return s.sendError(protocol.ErrMatchOver, "game over", idStr(msg.ID))
	}
	bs := boardStateSync(m, ev)
	_ = s.broadcastSync(bs)
	s.endGame(m, ev)
	return nil
}

func (s *session) handleDrawOffer(msg *protocol.ClientMsg) error {
	if !s.requireAuth() {
		return nil
	}
	var p protocol.DrawOffer
	if err := json.Unmarshal(msg.Payload, &p); err != nil {
		return s.sendError(protocol.ErrBadRequest, err.Error(), idStr(msg.ID))
	}
	m := s.currentMatch()
	if m == nil {
		return s.sendError(protocol.ErrMatchNotFound, "no active match", idStr(msg.ID))
	}
	// Broadcast draw_offered to the opponent.
	opponent := match.UserID("")
	if s.userID == m.WhiteUser() {
		opponent = m.BlackUser()
	} else {
		opponent = m.WhiteUser()
	}
	osess, ok := s.server.getSession(opponent)
	if !ok || osess.closed.Load() {
		return s.sendError(protocol.ErrMatchNotFound, "opponent not connected", idStr(msg.ID))
	}
	return osess.sendEvent("draw_offered", protocol.DrawOffered{
		MatchID:    p.MatchID,
		FromHandle: s.username,
	}, "")
}

func (s *session) handleDrawRespond(msg *protocol.ClientMsg) error {
	if !s.requireAuth() {
		return nil
	}
	var p protocol.AcceptDraw
	if err := json.Unmarshal(msg.Payload, &p); err != nil {
		return s.sendError(protocol.ErrBadRequest, err.Error(), idStr(msg.ID))
	}
	m := s.currentMatch()
	if m == nil {
		return s.sendError(protocol.ErrMatchNotFound, "no active match", idStr(msg.ID))
	}
	if !p.Accept {
		return s.sendEvent("server_notice", protocol.ServerNotice{
			Code:    "draw_declined",
			Message: "Draw offer declined",
			TS:      time.Now().UnixMilli(),
		}, idStr(msg.ID))
	}
	// Accepted: end the match as a draw.
	ev, err := m.Draw(string(s.userID), idStr(msg.ID))
	if err != nil {
		return s.sendError(protocol.ErrMatchOver, "cannot draw", idStr(msg.ID))
	}
	bs := boardStateSync(m, ev)
	_ = s.broadcastSync(bs)
	s.endGame(m, ev)
	return nil
}

func (s *session) handleQueueLeave() error {
	if !s.requireAuth() {
		return nil
	}
	_ = s.server.manager.LeaveQueue(s.userID)
	return nil
}

func (s *session) handleResumeMatch(msg *protocol.ClientMsg) error {
	if !s.requireAuth() {
		return nil
	}
	var p protocol.ResumeMatch
	if err := json.Unmarshal(msg.Payload, &p); err != nil {
		return s.sendError(protocol.ErrBadRequest, err.Error(), idStr(msg.ID))
	}
	mid := match.MatchID(0)
	fmt.Sscanf(p.MatchID, "%d", &mid)
	m, ok := s.server.manager.GetMatch(mid)
	if !ok {
		return s.sendError(protocol.ErrMatchNotFound, "match not found", idStr(msg.ID))
	}
	s.setMatch(m)
	s.cancelAbandonTimer()
	m.AddColleague(s.userID, s)
	// Backfill the reconnecting client with the current board state and clocks.
	bs := boardStateSync(m, match.Event{})
	_ = s.sendEvent("board_state_sync", bs, "")
	// Notify the opponent that the player reconnected.
	opponent := match.UserID("")
	if s.userID == m.WhiteUser() {
		opponent = m.BlackUser()
	} else {
		opponent = m.WhiteUser()
	}
	if osess, ok := s.server.getSession(opponent); ok && !osess.closed.Load() {
		// The opponent reconnected within the grace window: cancel their
		// pending abandonment timer so the match is not wrongly ended and no
		// timer goroutine is leaked.
		osess.cancelAbandonTimer()
		_ = osess.sendEvent("opponent_reconnected", protocol.OpponentReconnected{UserID: string(s.userID)}, "")
	}
	return nil
}

func (s *session) broadcastSync(bs protocol.BoardStateSync) error {
	m := s.currentMatch()
	if m == nil {
		return nil
	}
	players := protocol.Players{
		White: protocol.Player{UserID: string(m.WhiteUser()), Rating: 0, Connected: true},
		Black: protocol.Player{UserID: string(m.BlackUser()), Rating: 0, Connected: true},
	}
	wms, bms := m.ClockMs()
	bs.WhiteMS = int(wms)
	bs.BlackMS = int(bms)
	bs.Players = players
	// Send to sender and opponent.
	s.sendEvent("board_state_sync", bs, "")
	opponent := match.UserID("")
	if s.userID == m.WhiteUser() {
		opponent = m.BlackUser()
	} else {
		opponent = m.WhiteUser()
	}
	if osess, ok := s.server.getSession(opponent); ok {
		osess.sendEvent("board_state_sync", bs, "")
	}
	return nil
}

func (s *session) endGame(m *match.Match, ev match.Event) {
	wr, br := m.Ratings()
	winner := string(ev.Winner)
	var whiteDelta, blackDelta int
	switch ev.Status {
	case match.StatusCheckmate:
		if ev.Winner == m.WhiteUser() {
			whiteDelta = 16
			blackDelta = -16
		} else if ev.Winner == m.BlackUser() {
			whiteDelta = -16
			blackDelta = 16
		}
	case match.StatusResigned:
		if ev.Winner == m.WhiteUser() {
			whiteDelta = 16
			blackDelta = -16
		} else if ev.Winner == m.BlackUser() {
			whiteDelta = -16
			blackDelta = 16
		}
	case match.StatusDraw, match.StatusStalemate:
		whiteDelta = 0
		blackDelta = 0
	}
	_ = s.broadcastEvent("game_over", protocol.GameOver{
		MatchID:     m.ID().String(),
		Result:      ev.Status.String(),
		Reason:      ev.Reason.String(),
		WinnerID:    winner,
		WhiteRating: wr,
		BlackRating: br,
		WhiteDelta:  whiteDelta,
		BlackDelta:  blackDelta,
		FEN:         m.FEN(),
	})
}

func (s *session) broadcastEvent(typ string, payload any) error {
	m := s.currentMatch()
	if m == nil {
		return nil
	}
	s.sendEvent(typ, payload, "")
	opponent := match.UserID("")
	if s.userID == m.WhiteUser() {
		opponent = m.BlackUser()
	} else {
		opponent = m.WhiteUser()
	}
	if osess, ok := s.server.getSession(opponent); ok {
		osess.sendEvent(typ, payload, "")
	}
	return nil
}

func boardStateSync(m *match.Match, ev match.Event) protocol.BoardStateSync {
	turn := "white"
	if m.Front() == match.Black {
		turn = "black"
	}
	wms, bms := m.ClockMs()
	lastUci := m.LastMoveUCI()
	var from, to, san string
	if len(lastUci) >= 4 {
		from = lastUci[:2]
		to = lastUci[2:4]
		if len(lastUci) > 4 {
			san = lastUci[4:]
		}
	}
	return protocol.BoardStateSync{
		MatchID:    m.ID().String(),
		Fen:        m.FEN(),
		Turn:       turn,
		WhiteMS:    int(wms),
		BlackMS:    int(bms),
		Status:     m.StatusString(),
		Ply:        m.Ply(),
		Check:      m.InCheck(),
		LastMove:   protocol.LastMove{From: from, To: to, San: san, Uci: lastUci},
		LegalMoves: m.LegalMovesUCI(),
		Players: protocol.Players{
			White: protocol.Player{UserID: string(m.WhiteUser()), Rating: 0, Connected: true},
			Black: protocol.Player{UserID: string(m.BlackUser()), Rating: 0, Connected: true},
		},
	}
}
