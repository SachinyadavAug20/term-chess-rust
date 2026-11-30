package match

import "time"

// Sweeper expires friend rooms and purges disconnected queue tickets on a
// fixed tick (1 Hz).
type Sweeper struct {
	m    *GameManager
	stop chan struct{}
	done chan struct{}
	tick time.Duration
	now  func() time.Time
}

// NewSweeper returns a sweeper that ticks every second.
func NewSweeper(m *GameManager) *Sweeper {
	return &Sweeper{
		m:    m,
		stop: make(chan struct{}),
		done: make(chan struct{}),
		tick: time.Second,
		now:  time.Now,
	}
}

// Start runs the sweep loop in a background goroutine.
func (s *Sweeper) Start() {
	go s.run()
}

// Stop halts the sweep loop and waits for it to exit.
func (s *Sweeper) Stop() {
	close(s.stop)
	<-s.done
}

func (s *Sweeper) run() {
	defer close(s.done)
	ticker := time.NewTicker(s.tick)
	defer ticker.Stop()
	for {
		select {
		case <-ticker.C:
			s.sweep()
		case <-s.stop:
			return
		}
	}
}

// sweep expires friend rooms past their TTL and removes disconnected queue
// tickets.
func (s *Sweeper) sweep() {
	now := s.now()
	s.m.lock()
	defer s.m.unlock()

	for code, room := range s.m.friendRooms {
		if room.IsExpired(now) {
			room.state = roomExpired
			delete(s.m.friendRooms, code)
			if e := s.m.userIndex[room.creator]; e != nil {
				e.room = ""
				if e.match == 0 && !e.queued {
					delete(s.m.userIndex, room.creator)
				}
			}
			if room.opponent != "" {
				if e := s.m.userIndex[room.opponent]; e != nil {
					e.room = ""
					if e.match == 0 && !e.queued {
						delete(s.m.userIndex, room.opponent)
					}
				}
			}
		}
	}

	for tc, tickets := range s.m.queues {
		filtered := tickets[:0]
		for _, t := range tickets {
			if t.disconnected {
				if e := s.m.userIndex[t.userID]; e != nil {
					e.queued = false
					if e.match == 0 && e.room == "" {
						delete(s.m.userIndex, t.userID)
					}
				}
				continue
			}
			filtered = append(filtered, t)
		}
		s.m.queues[tc] = filtered
		if len(s.m.queues[tc]) == 0 {
			delete(s.m.queues, tc)
		}
	}
}
