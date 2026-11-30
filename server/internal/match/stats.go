package match

// Stats is a point-in-time snapshot of the GameManager registry.
type Stats struct {
	ActiveMatches int
	QueuedPlayers int
	FriendRooms   int
}

// Stats returns a snapshot of the registry.
func (m *GameManager) Stats() Stats {
	m.lock()
	defer m.unlock()
	s := Stats{ActiveMatches: len(m.activeMatches), FriendRooms: len(m.friendRooms)}
	for _, tickets := range m.queues {
		s.QueuedPlayers += len(tickets)
	}
	return s
}
