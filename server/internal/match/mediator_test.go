package match

import "testing"

func TestMatchImplementsChatContracts(t *testing.T) {
	m := newTestMatch()
	var c Colleague = m
	c.ReceiveMessage("alice", "hello")
	if m.status != StatusInProgress {
		t.Errorf("chat should not end match: %v", m.status)
	}
}
