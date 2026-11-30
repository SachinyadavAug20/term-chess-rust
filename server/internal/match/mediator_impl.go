package match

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
func (m *Match) ChatSeq() int { return m.chat.Seq() }

// ChatHistory returns a copy of the chat history.
func (m *Match) ChatHistory() []ChatEntry { return m.chat.History() }

// IsChatParticipant reports whether user is a registered chat participant.
func (m *Match) IsChatParticipant(user UserID) bool {
	m.mu.Lock()
	defer m.mu.Unlock()
	return m.chatUsers[user]
}
