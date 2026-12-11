package match

import (
	"github.com/termchess/chess/server/internal/protocol"
)

// ChatMediator is implemented by Match: it relays chat between colleagues
// (sessions) without them knowing each other, and tracks chat participants.
func (m *Match) SendMessage(from UserID, text string) {
	seq, out, allowed := m.chat.Send(from, text)
	if !allowed {
		return // rate limited: message dropped
	}
	m.mu.Lock()
	colleagues := make([]Colleague, 0, len(m.colleagues))
	for _, c := range m.colleagues {
		colleagues = append(colleagues, c)
	}
	_ = seq
	m.mu.Unlock()
	for _, c := range colleagues {
		c.ReceiveMessage(from, out)
	}
}

// BroadcastBoardState sends a board_state_sync to all colleagues of this
// match (human sessions and bots alike). It is called after a move is
// applied so every participant sees the updated board.
func (m *Match) BroadcastBoardState() {
	m.mu.Lock()
	colleagues := make([]Colleague, 0, len(m.colleagues))
	for _, c := range m.colleagues {
		colleagues = append(colleagues, c)
	}
	id := m.id
	fen := m.game.FEN()
	turn := "white"
	if m.deque.Front() == Black {
		turn = "black"
	}
	var lastUCI string
	if len(m.history) > 0 {
		lastUCI = m.history[len(m.history)-1].UCI
	}
	ply := len(m.history)
	_ = ply
	b := m.game.Board()
	side := m.game.Side()
	inCheck := b.IsAttacked(b.KingSquare(side), side.Opposite())
	status := m.status.String()
	whiteUser := m.white
	blackUser := m.black
	wms := m.clock.TimeLeft(White)
	bms := m.clock.TimeLeft(Black)
	m.mu.Unlock()

	bs := protocol.BoardStateSync{
		MatchID:  id.String(),
		Fen:      fen,
		Turn:     turn,
		WhiteMS:  int(wms),
		BlackMS:  int(bms),
		Status:   status,
		Ply:      ply,
		Check:    inCheck,
		LastMove: protocol.LastMove{},
		Players: protocol.Players{
			White: protocol.Player{UserID: string(whiteUser), Rating: 0, Connected: true},
			Black: protocol.Player{UserID: string(blackUser), Rating: 0, Connected: true},
		},
	}
	if len(lastUCI) >= 4 {
		bs.LastMove = protocol.LastMove{
			From: lastUCI[:2],
			To:   lastUCI[2:4],
			San:  "",
			Uci:  lastUCI,
		}
	}
	for _, mv := range m.game.LegalMoves() {
		bs.LegalMoves = append(bs.LegalMoves, mv.UCI())
	}
	for _, c := range colleagues {
		c.ReceiveBoardState(bs)
	}
}

// AddUser registers a user as a chat participant.
func (m *Match) AddUser(user UserID) {
	m.mu.Lock()
	defer m.mu.Unlock()
	m.chatUsers[user] = true
}

// RemoveUser unregisters a user as a chat participant.
func (m *Match) RemoveUser(user UserID) {
	m.mu.Lock()
	defer m.mu.Unlock()
	delete(m.chatUsers, user)
}

// AddColleague registers a session colleague so it receives chat broadcasts.
// It is exported so the WebSocket transport can wire sessions into a match.
func (m *Match) AddColleague(user UserID, c Colleague) {
	m.mu.Lock()
	defer m.mu.Unlock()
	m.colleagues[user] = c
	m.chatUsers[user] = true
}

// RemoveColleague unregisters a session colleague.
func (m *Match) RemoveColleague(user UserID) {
	m.mu.Lock()
	defer m.mu.Unlock()
	delete(m.colleagues, user)
	delete(m.chatUsers, user)
}

// ChatSeq returns the current chat sequence number.
func (m *Match) ChatSeq() int {
	if m.chat == nil {
		return 0
	}
	return m.chat.Seq()
}

// ChatHistory returns a copy of the chat history.
func (m *Match) ChatHistory() []ChatEntry { return m.chat.History() }

// IsChatParticipant reports whether user is a registered chat participant.
func (m *Match) IsChatParticipant(user UserID) bool {
	m.mu.Lock()
	defer m.mu.Unlock()
	return m.chatUsers[user]
}

// ReceiveBoardState implements match.Colleague. Match is the source of board
// state, not a consumer, so this is a no-op.
func (m *Match) ReceiveBoardState(bs protocol.BoardStateSync) {
	_ = bs
}
