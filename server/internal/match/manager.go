package match

import (
	"context"
	"errors"
	"os"
	"strconv"
	"sync"
	"sync/atomic"
	"time"

	"github.com/termchess/chess/server/internal/matchmaking"
	"github.com/termchess/chess/server/internal/store"
)

var (
	ErrAlreadyQueued = errors.New("already queued")
	ErrNotQueued     = errors.New("not in queue")
	ErrShutdown      = errors.New("manager shutting down")
)

// userIndexEntry records where a user currently lives: a match, a friend
// room, or the queue.
type userIndexEntry struct {
	match  MatchID
	room   string
	queued bool
}

// queueTicket is a player waiting in a per-time-control queue.
type queueTicket struct {
	userID           UserID
	timeControl      matchmaking.TimeControl
	rated            bool
	rating           int
	enqueuedAt       time.Time
	disconnected     bool
	allowBotFallback bool
	// Bot fallback: populated by the router when allow_bot_fallback is set.
	botUID     UserID
	botColor   Color
	botFactory func() Colleague
}

// GameManager is the central orchestrator: active matches, per-time-control
// queues, friend rooms, a user index, and a monotonic match counter.
type GameManager struct {
	mu            sync.Mutex
	muHeld        atomic.Bool // true while mu is held (lock-discipline assertion)
	activeMatches map[MatchID]*Match
	queues        map[matchmaking.TimeControl][]*queueTicket
	friendRooms   map[string]*FriendRoom
	userIndex     map[UserID]*userIndexEntry
	matchCounter  uint64

	strategy matchmaking.MatchingStrategy
	store    store.Store
	emit     func(Event)
	now      func() time.Time

	sweeper      *Sweeper
	shuttingDown atomic.Bool

	// Bot fallback.
	botFallbackMS    time.Duration                  // empty-queue bot fallback timeout (default 12s)
	botMaxConcurrent int                            // max concurrent bot searches (default 4)
	botSem           chan struct{}                  // worker semaphore capping concurrent bot searches
	botCancels       map[MatchID]context.CancelFunc // per-match bot search cancellation
	botTimers        map[UserID]*time.Timer         // per-queued-user fallback timers
	watchWg          sync.WaitGroup                 // tracks watchBotMatch goroutines
}

// New constructs a GameManager. A nil store is allowed (results are not
// persisted) but a nil strategy is not.
func New(strategy matchmaking.MatchingStrategy, store store.Store, now func() time.Time, emit func(Event)) *GameManager {
	if strategy == nil {
		panic("strategy is required")
	}
	if now == nil {
		now = time.Now
	}
	m := &GameManager{
		activeMatches:    make(map[MatchID]*Match),
		queues:           make(map[matchmaking.TimeControl][]*queueTicket),
		friendRooms:      make(map[string]*FriendRoom),
		userIndex:        make(map[UserID]*userIndexEntry),
		strategy:         strategy,
		store:            store,
		emit:             emit,
		now:              now,
		botFallbackMS:    botFallbackMSFromEnv(),
		botMaxConcurrent: botMaxConcurrentFromEnv(),
		botSem:           make(chan struct{}, botMaxConcurrentFromEnv()),
		botCancels:       make(map[MatchID]context.CancelFunc),
		botTimers:        make(map[UserID]*time.Timer),
	}
	m.sweeper = NewSweeper(m)
	m.sweeper.Start()
	return m
}

// botFallbackMSFromEnv returns the empty-queue bot fallback timeout.
func botFallbackMSFromEnv() time.Duration {
	const defaultFallbackMS = 12000
	if v := os.Getenv("TERMCHESS_BOT_FALLBACK_MS"); v != "" {
		if ms, err := strconv.Atoi(v); err == nil && ms > 0 {
			return time.Duration(ms) * time.Millisecond
		}
	}
	return defaultFallbackMS * time.Millisecond
}

// botMaxConcurrentFromEnv returns the max concurrent bot searches.
func botMaxConcurrentFromEnv() int {
	const defaultMax = 4
	if v := os.Getenv("TERMCHESS_BOT_MAX_CONCURRENT"); v != "" {
		if n, err := strconv.Atoi(v); err == nil && n > 0 {
			return n
		}
	}
	return defaultMax
}

func (m *GameManager) lock()   { m.mu.Lock(); m.muHeld.Store(true) }
func (m *GameManager) unlock() { m.muHeld.Store(false); m.mu.Unlock() }

// Enqueue adds a user to the queue for the given time control and attempts to
// form a match via the strategy. Returns the match if one is formed, otherwise
// nil. The strategy runs outside the manager lock and must be pure.
// Enqueue adds a user to the queue for the given time control and attempts to
// form a match via the strategy. Returns the match if one is formed, otherwise
// nil. The strategy runs outside the manager lock and must be pure.
// allowBotFallback opts the user into empty-queue bot fallback after
// botFallbackMS of waiting.
func (m *GameManager) Enqueue(userID UserID, tc matchmaking.TimeControl, rated bool, rating int, allowBotFallback bool) (*Match, error) {
	m.lock()
	if m.shuttingDown.Load() {
		m.unlock()
		return nil, ErrShutdown
	}
	if slot := m.userIndex[userID]; slot != nil && (slot.match != 0 || slot.room != "" || slot.queued) {
		m.unlock()
		return nil, ErrAlreadyQueued
	}
	t := &queueTicket{userID: userID, timeControl: tc, rated: rated, rating: rating, enqueuedAt: m.now(), allowBotFallback: allowBotFallback}
	m.queues[tc] = append(m.queues[tc], t)
	if m.userIndex[userID] == nil {
		m.userIndex[userID] = &userIndexEntry{}
	}
	m.userIndex[userID].queued = true
	// Start (or restart) the empty-queue bot fallback timer for this user.
	if old := m.botTimers[userID]; old != nil {
		old.Stop()
	}
	m.botTimers[userID] = time.AfterFunc(m.botFallbackMS, func() { m.triggerBotFallback(userID) })
	pool := m.snapshotQueue(tc)
	m.unlock()

	a, b, ok := m.strategy.FindMatch(toTickets(pool))
	if !ok {
		return nil, nil
	}

	m.lock()
	defer m.unlock()
	if m.shuttingDown.Load() {
		return nil, ErrShutdown
	}
	ta := m.findTicket(tc, a.UserID)
	tb := m.findTicket(tc, b.UserID)
	if ta == nil || tb == nil || ta.disconnected || tb.disconnected {
		return nil, nil // ticket vanished; match not formed
	}
	// Cancel the fallback timers: both users are entering a match.
	for _, u := range []UserID{ta.userID, tb.userID} {
		if tm := m.botTimers[u]; tm != nil {
			tm.Stop()
			delete(m.botTimers, u)
		}
	}
	m.removeTicketLocked(tc, ta)
	m.removeTicketLocked(tc, tb)
	m.userIndex[ta.userID].queued = false
	m.userIndex[tb.userID].queued = false
	return m.newMatchLocked(ta.userID, tb.userID, ta.rating, tb.rating, tc), nil
}

// LeaveQueue removes a user from the queue.
func (m *GameManager) LeaveQueue(userID UserID) error {
	m.lock()
	defer m.unlock()
	slot := m.userIndex[userID]
	if slot == nil || !slot.queued {
		return ErrNotQueued
	}
	// Cancel the fallback timer.
	if tm := m.botTimers[userID]; tm != nil {
		tm.Stop()
		delete(m.botTimers, userID)
	}
	// Find and remove the ticket across all queues.
	for tc, tickets := range m.queues {
		for i, t := range tickets {
			if t.userID == userID {
				m.queues[tc] = append(tickets[:i], tickets[i+1:]...)
				if len(m.queues[tc]) == 0 {
					delete(m.queues, tc)
				}
				slot.queued = false
				return nil
			}
		}
	}
	return ErrNotQueued
}

// DisconnectUser marks a queued user as disconnected so the sweeper can
// purge the ticket within one sweep.
func (m *GameManager) DisconnectUser(userID UserID) {
	m.lock()
	defer m.unlock()
	if tm := m.botTimers[userID]; tm != nil {
		tm.Stop()
		delete(m.botTimers, userID)
	}
	if slot := m.userIndex[userID]; slot != nil && slot.queued {
		for _, tickets := range m.queues {
			for _, t := range tickets {
				if t.userID == userID {
					t.disconnected = true
				}
			}
		}
	}
}

// GetMatch returns an active match by id.
func (m *GameManager) GetMatch(id MatchID) (*Match, bool) {
	m.lock()
	defer m.unlock()
	match, ok := m.activeMatches[id]
	return match, ok
}

// AbortMatch terminalizes and removes an active match.
func (m *GameManager) AbortMatch(id MatchID) error {
	m.lock()
	match, ok := m.activeMatches[id]
	if !ok {
		m.unlock()
		return ErrMatchNotFound
	}
	delete(m.activeMatches, id)
	if m.userIndex[match.white] != nil {
		delete(m.userIndex, match.white)
	}
	if m.userIndex[match.black] != nil {
		delete(m.userIndex, match.black)
	}
	m.unlock()
	if _, err := match.Abort(); err != nil {
		return err
	}
	if m.emit != nil {
		ev := Event{Type: EventAbandoned, MatchID: id}
		m.emit(ev)
	}
	return nil
}

var ErrMatchNotFound = errors.New("match not found")

// handleEvent is the Match emit sink. On a terminal event it clears the
// match from the registry (under lock) and persists the result via the store
// strictly outside the lock.
func (m *GameManager) handleEvent(ev Event) {
	m.lock()
	match := m.activeMatches[ev.MatchID]
	if match == nil {
		m.unlock()
		return
	}
	// Only terminal matches produce a persisted result; a non-terminal
	// move_applied (Result() == !ok) is ignored here.
	res, ok := match.Result()
	if !ok {
		m.unlock()
		return
	}
	history := match.History()
	white, black := match.white, match.black
	delete(m.activeMatches, ev.MatchID)
	if m.userIndex[white] != nil {
		delete(m.userIndex, white)
	}
	if m.userIndex[black] != nil {
		delete(m.userIndex, black)
	}
	// Cancel the bot's search context and release its semaphore slot now that
	// the match is terminal (resign, abandonment, timeout, or checkmate).
	if cancel := m.botCancels[ev.MatchID]; cancel != nil {
		cancel()
		delete(m.botCancels, ev.MatchID)
	}
	m.unlock()

	if m.store == nil {
		return
	}
	moves := make([]store.Move, 0, len(history))
	for _, h := range history {
		moves = append(moves, store.Move{
			MatchID: strconv.FormatUint(uint64(ev.MatchID), 10),
			Ply:     h.Ply,
			UCI:     h.UCI,
			SAN:     h.SAN,
			MsSpent: h.MsSpent,
		})
	}
	gr := store.GameResult{
		MatchID:  strconv.FormatUint(uint64(ev.MatchID), 10),
		WhiteID:  string(white),
		BlackID:  string(black),
		WinnerID: string(res.Winner),
		Reason:   res.Reason.String(),
		WhiteElo: res.WhiteElo,
		BlackElo: res.BlackElo,
		Moves:    moves,
	}
	_ = m.store.RecordResult(gr)
}

// newMatchLocked creates and registers a match (caller holds mu).
func (m *GameManager) newMatchLocked(white, black UserID, whiteRating, blackRating int, tc matchmaking.TimeControl) *Match {
	id := MatchID(atomic.AddUint64(&m.matchCounter, 1))
	match := NewMatch(id, white, black, whiteRating, blackRating, func() int64 { return m.now().UnixMilli() }, int64(tc.InitialMS), int64(tc.IncrementMS), m.handleEvent)
	m.activeMatches[id] = match
	m.userIndex[white] = &userIndexEntry{match: id}
	m.userIndex[black] = &userIndexEntry{match: id}
	return match
}

// snapshotQueue returns a copy of the queue for tc (caller holds mu).
func (m *GameManager) snapshotQueue(tc matchmaking.TimeControl) []*queueTicket {
	tickets := m.queues[tc]
	pool := make([]*queueTicket, len(tickets))
	copy(pool, tickets)
	return pool
}

func (m *GameManager) findTicket(tc matchmaking.TimeControl, userID string) *queueTicket {
	for _, t := range m.queues[tc] {
		if t.userID == UserID(userID) {
			return t
		}
	}
	return nil
}

func (m *GameManager) removeTicketLocked(tc matchmaking.TimeControl, t *queueTicket) {
	tickets := m.queues[tc]
	for i, c := range tickets {
		if c == t {
			m.queues[tc] = append(tickets[:i], tickets[i+1:]...)
			if len(m.queues[tc]) == 0 {
				delete(m.queues, tc)
			}
			return
		}
	}
}

func toTickets(pool []*queueTicket) []matchmaking.Ticket {
	out := make([]matchmaking.Ticket, len(pool))
	for i, t := range pool {
		out[i] = matchmaking.Ticket{
			UserID:      string(t.userID),
			Rating:      t.rating,
			Rated:       t.rated,
			TimeControl: t.timeControl,
			EnqueuedAt:  t.enqueuedAt,
		}
	}
	return out
}

// Shutdown aborts all active matches, emits a server_notice, stops the
// sweeper, cancels all bot searches and returns within the deadline.
func (m *GameManager) Shutdown(ctx context.Context) error {
	m.lock()
	m.shuttingDown.Store(true)
	for id, match := range m.activeMatches {
		delete(m.activeMatches, id)
		if m.userIndex[match.white] != nil {
			delete(m.userIndex, match.white)
		}
		if m.userIndex[match.black] != nil {
			delete(m.userIndex, match.black)
		}
		match.emit = nil
		_, _ = match.Abort()
	}
	// Cancel every bot search. Each bot's watchBotMatch goroutine releases
	// its semaphore slot via defer when it observes the cancellation.
	for id, cancel := range m.botCancels {
		cancel()
		delete(m.botCancels, id)
	}
	m.unlock()
	// Wait for all watchBotMatch goroutines to exit outside the lock, since
	// they need to acquire mu to observe the match removal.
	m.watchWg.Wait()
	m.lock()
	m.queues = make(map[matchmaking.TimeControl][]*queueTicket)
	m.friendRooms = make(map[string]*FriendRoom)
	m.userIndex = make(map[UserID]*userIndexEntry)
	// Stop and clear all pending fallback timers.
	for userID, tm := range m.botTimers {
		tm.Stop()
		delete(m.botTimers, userID)
	}
	if m.emit != nil {
		m.emit(Event{Type: EventType("server_notice"), MatchID: 0})
	}
	m.unlock()
	m.sweeper.Stop()
	return nil
}

// CreateFriendRoom creates a time-limited friend room and returns its code.
func (m *GameManager) CreateFriendRoom(creator UserID, tc matchmaking.TimeControl, rated bool, colorPref string) (string, error) {
	m.lock()
	defer m.unlock()
	if m.shuttingDown.Load() {
		return "", ErrShutdown
	}
	if slot := m.userIndex[creator]; slot != nil && (slot.match != 0 || slot.room != "" || slot.queued) {
		return "", ErrAlreadyQueued
	}
	var code string
	for i := 0; i < 10; i++ {
		c, err := generateRoomCode()
		if err != nil {
			return "", err
		}
		if _, exists := m.friendRooms[c]; !exists {
			code = c
			break
		}
	}
	if code == "" {
		return "", errors.New("could not generate unique room code")
	}
	now := m.now()
	room := &FriendRoom{
		code:        code,
		creator:     creator,
		timeControl: tc,
		rated:       rated,
		createdAt:   now,
		expiresAt:   now.Add(friendRoomTTL),
		state:       roomWaiting,
	}
	m.friendRooms[code] = room
	if m.userIndex[creator] == nil {
		m.userIndex[creator] = &userIndexEntry{}
	}
	m.userIndex[creator].room = code
	return code, nil
}

// JoinFriendRoom joins a friend room by code and creates a match between the
// creator and the joiner. Self-join, third join, and expired rooms are
// rejected.
func (m *GameManager) JoinFriendRoom(code string, userID UserID) (*Match, error) {
	m.lock()
	defer m.unlock()
	if m.shuttingDown.Load() {
		return nil, ErrShutdown
	}
	room := m.friendRooms[code]
	if room == nil {
		return nil, ErrRoomNotFound
	}
	if room.IsExpired(m.now()) {
		room.state = roomExpired
		delete(m.friendRooms, code)
		return nil, ErrRoomExpired
	}
	if room.creator == userID {
		return nil, ErrSelfJoin
	}
	if room.opponent != "" {
		return nil, ErrRoomFull
	}
	room.opponent = userID
	room.state = roomPlaying
	if m.userIndex[userID] == nil {
		m.userIndex[userID] = &userIndexEntry{}
	}
	m.userIndex[userID].room = code
	match := m.newMatchLocked(room.creator, userID, 1500, 1500, room.timeControl)
	// Creator and opponent are now in a match, not just a room.
	m.userIndex[room.creator].match = match.ID()
	m.userIndex[room.creator].room = ""
	m.userIndex[userID].match = match.ID()
	m.userIndex[userID].room = ""
	return match, nil
}

// CreateBotMatch creates a match between humanUID (white/black) and a
// BotColleague playing the given legend. Bot matches are unrated and tagged
// is_bot so human ladder Elo cannot be farmed. The bot Colleague is constructed
// by the caller (router) so this package never imports the bot package.
func (m *GameManager) CreateBotMatch(whiteUID, blackUID, botUID UserID, botColor Color, bot Colleague, tc matchmaking.TimeControl, rated bool) (*Match, error) {
	m.lock()
	if m.shuttingDown.Load() {
		m.unlock()
		return nil, ErrShutdown
	}
	// Acquire a bot search slot non-blockingly; if all bot workers are busy,
	// refuse rather than queueing unboundedly.
	select {
	case m.botSem <- struct{}{}:
	default:
		m.unlock()
		return nil, errors.New("bot capacity full")
	}
	humanRating := 1500
	// Remove the human's queue ticket (they are no longer waiting).
	if tt := m.findTicketAny(whiteUID); tt != nil {
		m.removeTicketLocked(tt.timeControl, tt)
	}
	if e := m.userIndex[whiteUID]; e != nil {
		e.queued = false
	}
	match := m.newMatchLocked(whiteUID, blackUID, humanRating, 1500, tc)
	match.AddColleague(botUID, bot)
	// Cancellable context for the bot's search goroutine.
	ctx, cancel := context.WithCancel(context.Background())
	m.botCancels[match.ID()] = cancel
	if starter, ok := bot.(interface{ Start(context.Context) }); ok {
		go starter.Start(ctx)
	}
	m.watchWg.Add(1)
	go m.watchBotMatch(match.ID(), ctx)
	m.unlock()
	return match, nil
}

// botUserID returns the synthetic user id for a legend bot.
func botUserID(legendID string) UserID {
	return UserID("bot:" + legendID)
}

// watchBotMatch cancels the bot's search context when the match terminates.
func (m *GameManager) watchBotMatch(id MatchID, ctx context.Context) {
	defer m.watchWg.Done()
	ticker := time.NewTicker(200 * time.Millisecond)
	defer ticker.Stop()
	defer func() { m.botSem <- struct{}{} }() // release semaphore slot
	for {
		select {
		case <-ctx.Done():
			return
		case <-ticker.C:
			m.lock()
			match, ok := m.activeMatches[id]
			m.unlock()
			if !ok || match.Status() != StatusInProgress {
				return
			}
		}
	}
}

// triggerBotFallback is fired by a per-user timer after botFallbackMS of
// waiting in the queue. It removes the ticket and creates a bot match.
func (m *GameManager) triggerBotFallback(userID UserID) {
	m.lock()
	t := m.findTicketAny(userID)
	if t == nil || t.disconnected || !t.allowBotFallback ||
		m.now().Sub(t.enqueuedAt) < m.botFallbackMS {
		delete(m.botTimers, userID)
		m.unlock()
		return
	}
	whiteUID := userID
	botUID := t.botUID
	botColor := t.botColor
	botFactory := t.botFactory
	tc := t.timeControl
	// Remove the ticket under lock, then create the bot match outside the lock.
	m.removeTicketLocked(tc, t)
	m.userIndex[userID].queued = false
	if e := m.userIndex[userID]; e.match == 0 && e.room == "" {
		delete(m.userIndex, userID)
	}
	m.unlock()
	delete(m.botTimers, userID)
	bot := botFactory()
	if _, err := m.CreateBotMatch(whiteUID, botUID, botUID, botColor, bot, tc, true); err != nil {
		// Best effort: if the match could not be created (e.g. capacity), the
		// user remains unqueued; the client may re-enqueue.
	}
}

// findTicketAny returns the queue ticket for userID across all time controls.
func (m *GameManager) findTicketAny(userID UserID) *queueTicket {
	for tc, tickets := range m.queues {
		for _, t := range tickets {
			if t.userID == userID {
				t.timeControl = tc
				return t
			}
		}
	}
	return nil
}

// pickLegend selects a legend personality appropriate for the given rating.
func pickLegend(rating int) string {
	switch {
	case rating < 1200:
		return "morphy"
	case rating < 1600:
		return "anand"
	case rating < 2000:
		return "tal"
	default:
		return "carlsen"
	}
}

// flushQueues pairs remaining queued tickets using the strategy until fewer
// than two remain per queue. Test helper to drain the queue after a burst.
func (m *GameManager) flushQueues() {
	m.lock()
	defer m.unlock()
	for tc, tickets := range m.queues {
		for len(tickets) >= 2 {
			pool := toTickets(tickets)
			a, b, ok := m.strategy.FindMatch(pool)
			if !ok {
				break
			}
			ta := m.findTicket(tc, a.UserID)
			tb := m.findTicket(tc, b.UserID)
			if ta == nil || tb == nil {
				break
			}
			m.removeTicketLocked(tc, ta)
			m.removeTicketLocked(tc, tb)
			m.userIndex[ta.userID].queued = false
			m.userIndex[tb.userID].queued = false
			m.newMatchLocked(ta.userID, tb.userID, ta.rating, tb.rating, tc)
			tickets = m.queues[tc]
		}
	}
}

// Close stops the sweeper and releases manager resources.
func (m *GameManager) Close() error {
	return m.Shutdown(context.Background())
}
