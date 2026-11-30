# 02 — Go Server: GameManager, Matchmaking, Mediator, and WebSocket Transport

> Status: **Approved design baseline** · Packages: `internal/match`, `internal/matchmaking`,
> `internal/transport/ws`, `internal/store` · Tickets: `TICKET-07` … `TICKET-10`

---

## 1. Objectives

1. A single, thread-safe **`GameManager`** orchestrator owns all live state: matches, the
   matchmaking queues, friend rooms, and the match counter.
2. Matchmaking policy is a **Strategy** (`MatchingStrategy`) with two implementations:
   `ScoreBasedMatching` (default) and `FriendCodeMatching`.
3. Chat is routed by the **Mediator** pattern: `Match` is the `ChatMediator`, `Session` is the
   `Colleague`. `GameManager` never sees chat payloads.
4. Every state transition is serialized and idempotent; disconnects, resignations, and timeouts
   are handled without leaking goroutines or matches.
5. Ratings are persisted transactionally at game over.

---

## 2. Package Map

```
internal/match/
  manager.go      GameManager, registries, lifecycle, sweeper
  match.go        Match: turn deque, clocks, history, endGame
  mediator.go     ChatMediator, Colleague interfaces + ChatMessage
  clock.go        Clock: per-side remaining, ticking, timeout callback
  elo.go          Rating math (pure functions)
internal/matchmaking/
  matchmaking.go  MatchingStrategy interface, Pairing, Ticket
  score_based.go  ScoreBasedMatching with dynamic tolerance
  friend_code.go  FriendCodeMatching adapter over GameManager rooms
internal/store/
  store.go        interfaces + domain records
  sqlite.go       implementation, prepared statements, tx helpers
  migrations/0001_init.sql
internal/transport/ws/
  server.go       http.Handler, upgrade, origin check
  session.go      read/write pumps, auth state machine, enqueue
  router.go       ClientMessage → manager call
  ratelimit.go    token bucket
```

---

## 3. Domain Types

```go
// internal/match
type MatchID string   // "m_" + 8 chars base32
type UserID  string   // "u_" + 8 chars base32

type Player struct {
    UserID   UserID
    Username string
    Rating   int
    Color    chess.Color
    Session  Colleague   // nil while disconnected
    Online   bool
    ConnectedAt time.Time
}

type Outcome struct {
    Result  Result   // WhiteWin | BlackWin | Draw
    Reason  Reason   // Checkmate | Resignation | Timeout | Abandonment | Stalemate | …
    WinnerID UserID  // empty on draw
}
```

---

## 4. `Match` — lifecycle, turn deque, clocks

```go
type Match struct {
    ID          MatchID
    Rated       bool
    TimeControl TimeControl   // InitialMS, IncrementMS
    CreatedAt   time.Time

    mu       sync.Mutex
    game     *chess.Game
    status   Status           // Waiting | InProgress | Completed | Aborted
    players  [2]*Player       // index 0 = White, 1 = Black
    turnDeque deque[chess.Color]  // front = to move; length 2

    clocks   *Clock
    history  []MoveRecord
    chat     []ChatMessage    // mediator-owned, cap 200, seq monotonic
    chatSeq  uint64
    chatSeen map[UserID]time.Time  // per-user chat rate limiting

    result   *Outcome
    endedAt  time.Time
    grace    map[UserID]*GraceTimer  // disconnect grace

    idem     *IDCache         // last 32 (msg_id → reply) per player
    stopCh   chan struct{}
    emit     func(UserID, protocol.ServerEvent)  // injected sink; never touches sockets directly
}
```

### 4.1 Status machine

```mermaid
stateDiagram-v2
    [*] --> Waiting: NewMatch (friend room / queue pair)
    Waiting --> InProgress: both players attached
    Waiting --> Aborted: opponent never joined (60s)
    InProgress --> Completed: checkmate | resign | timeout | draw | abandonment
    InProgress --> Aborted: both disconnect | server shutdown
    Completed --> [*]
    Aborted --> [*]
```

Only `Start()`, `ApplyMove()`, `Resign()`, `EndGame()`, `MarkDisconnected()`, `Reattach()` mutate
state, and each is guarded by `m.mu`.

### 4.2 Turn deque

```go
type deque[T any] struct{ items []T }
func (d *deque[T]) Front() T
func (d *deque[T]) Rotate()  // front moves to back
```

- Constructed as `[White, Black]`.
- `currentTurn()` = `Front()`.
- After a successful move: `Rotate()` → `[Black, White]`.
- On `COMPLETED`: deque cleared.
- Rejected when `status != InProgress` (`ErrMatchNotActive`).

**Why a deque and not a bool:** it encodes turn ownership and naturally supports future variants
(team chess, 3-player) without changing the call sites; more importantly it makes the "exactly one
mover per ply" invariant structural rather than a convention.

### 4.3 Move application path

```go
func (m *Match) ApplyMove(p *Player, req MakeMovePayload) (protocol.ServerEvent, error) {
    m.mu.Lock()
    defer m.mu.Unlock()

    if m.status != InProgress { return nil, ErrMatchNotActive }
    if m.turnDeque.Front() != p.Color { return nil, ErrNotYourTurn }

    move, err := chess.ParseUCI(req.From + req.To + promotionSuffix(req.Promotion))
    if err != nil { return nil, protocol.NewError("bad_request", err) }

    res, err := m.game.Apply(move)          // engine validates fully
    if err != nil { return nil, protocol.MapEngineError(err) }

    m.history = append(m.history, MoveRecord{...})
    m.turnDeque.Rotate()
    m.clocks.SwitchTo(m.currentTurn(), now)

    ev := m.boardSync()                      // per-recipient decoration happens in broadcast
    if terminal(res.Status) {
        m.finishLocked(outcomeFromStatus(res.Status))
    }
    return ev, nil
}
```

`broadcast(ev)` is called **after** `Unlock()` (or deferred to a queued dispatcher) because the
sink may enqueue to a socket whose write pump needs the manager lock indirectly. The implementation
collects recipients inside the lock, releases, then emits. `// LOCK ORDER:` comment mandatory.

### 4.4 Clock

```go
type Clock struct {
    initial   time.Duration
    increment time.Duration
    remaining [2]time.Duration  // by color index
    active    chess.Color
    running   bool
    lastTick  time.Time
}
func (c *Clock) Start(now time.Time)
func (c *Clock) SwitchTo(next chess.Color, now time.Time)  // deduct + add increment
func (c *Clock) Pause(now time.Time)   // on disconnect of the active player
func (c *Clock) Resume(now time.Time)
func (c *Clock) Snapshot(now time.Time) ClockState
```

- One `time.Ticker` per match at **250 ms**; on each tick the match checks for expiry of the
  active side. Tick goroutine exits on `stopCh`.
- Expiry → `EndGame(Timeout, winner = opponent)`. The clock is authoritative; client clocks are
  cosmetic.
- Disconnect of the player on the move pauses the clock for the grace window (30 s), then
  abandonment ends the game.
- Increment is applied on `SwitchTo` (Fischer increment), not on move receipt.

### 4.5 End of game & Elo

```go
func (m *Match) finishLocked(out Outcome) {
    m.status = Completed
    m.endedAt = time.Now()
    m.result = &out
    m.clocks.Pause(...)
    close(m.stopCh)
    // rating computation performed by GameManager in a store transaction:
    //   manager.onMatchEnded(m, out)
}
```

Elo (`internal/match/elo.go`, pure functions, exhaustively unit-tested):

```
expected(a,b) = 1 / (1 + 10^((b-a)/400))
score: win=1, draw=0.5, loss=0
K: 40 if games_played < 30, 32 if rating < 2400, 16 otherwise
delta = round(K * (score - expected))
floor: rating never below 100
```

- **Rated quick matches only.** Friend rooms default `rated:false`; if `rated:true`, both players
  must have ≥ 5 games.
- **Resignation** applies a normal loss delta (no artificial `-50`). The reference's "-50 penalty"
  is preserved as a *configuration knob* `TERMCHESS_RESIGN_PENALTY` that, when > 0, is added to the
  loser's delta (default `0` — modern Elo is zero-sum). Documented deviation, approved.
- **Abandonment** applies the loss delta plus `abandonment_penalty` (default 10) to discourage
  rage-quitting; the winner still receives the standard win delta (rating pool inflation is
  bounded by a periodic rating recalibration job — deferred to v1.1, noted in README roadmap).
- Draw deltas are computed per player against each other, summing to ~0.

Persisted atomically:

```go
store.RecordResult(ctx, ResultRecord{
    MatchID, Result, Reason, EndedAt, FinalFEN, PGN,
    White: PlayerRating{UserID, Before, After, Delta},
    Black: PlayerRating{UserID, Before, After, Delta},
    Moves: []MoveRecord{...},
})
```

---

## 5. Mediator Pattern (chat)

```go
// internal/match/mediator.go
type Colleague interface {
    UserID() UserID
    Color() chess.Color
    Deliver(protocol.ServerEvent) bool  // returns false if the socket queue is full
}

type ChatMediator interface {
    AddUser(c Colleague)
    RemoveUser(id UserID)
    SendMessage(from Colleague, text string) error
    History() []ChatMessage
}

type ChatMessage struct {
    MatchID  MatchID
    Seq      uint64
    From     UserID
    Username string
    Text     string
    System   bool
    At       time.Time
}
```

`Match` implements `ChatMediator`:

```go
func (m *Match) SendMessage(from Colleague, text string) error {
    clean, err := sanitizeChat(text)           // trim, strip control/ANSI, clamp 500 runes
    if err != nil { return err }
    m.mu.Lock()
    defer m.mu.Unlock()

    if !m.hasParticipant(from.UserID()) { return ErrNotInMatch }
    if !m.chatAllowed(from.UserID(), time.Now()) { return ErrChatRateLimited }

    m.chatSeq++
    msg := ChatMessage{Seq: m.chatSeq, From: from.UserID(), Username: ..., Text: clean, At: now}
    m.chat = append(m.chat, msg)
    if len(m.chat) > 200 { m.chat = m.chat[len(m.chat)-200:] }

    recipients := m.recipientsLocked()          // both players + spectators
    go m.deliverAll(recipients, protocol.ChatBroadcast(msg))  // or bounded dispatcher
    return nil
}
```

Guarantees:

- **Isolation:** recipients are computed from `m.players` (+ `m.spectators`); no global broadcast
  path exists. A message cannot leak between matches.
- **Ordering:** `Seq` is monotonically increasing per match under `m.mu`; recipients see a total
  order per match.
- **Echo:** the sender also receives the broadcast (single code path, no client-side
  reconciliation).
- **System messages** (`System:true`) are injected by the match itself for join/leave/draw offers.
- **Backpressure:** `Deliver` returns false when the session queue is saturated; the match marks
  that colleague for disconnection rather than blocking. Chat is never allowed to stall a game.

`GameManager` has **no** chat API. This is enforced by a test that asserts
`manager.go` does not import the chat dispatcher (see TICKET-10 acceptance criteria, checked via
`grep -c "SendMessage" manager.go == 0`).

---

## 6. `GameManager` — the singleton orchestrator

```go
type GameManager struct {
    mu sync.RWMutex

    activeMatches map[MatchID]*Match
    matchCounter  uint64                    // atomic, monotonic, for IDs/metrics

    queues map[TimeControlKey]*Queue        // per time-control waiting list
    friendRooms map[string]*FriendRoom      // code → room
    userIndex map[UserID]*MatchID           // active match lookup for reconnect

    strategies map[string]matchmaking.MatchingStrategy  // "score", "friend"

    store    store.Store
    cfg      Config
    log      *slog.Logger
    metrics  *Metrics
    now      func() time.Time               // injectable clock for tests

    sweeperStop chan struct{}
}
```

### 6.1 Construction & lifecycle

```go
func NewGameManager(cfg Config, st store.Store, log *slog.Logger) *GameManager
func (g *GameManager) Start(ctx context.Context)   // sweeper + match janitor
func (g *GameManager) Shutdown(ctx context.Context) // abort matches, snapshot, close store
```

Singleton in production: constructed once in `cmd/chessd/main.go` and injected into the WS server.
In tests, constructed per test — "singleton" means *one instance per server process*, not a global
variable. (No `init()` globals; that would make tests order-dependent.)

### 6.2 Public API

```go
// Sessions
func (g *GameManager) Authenticate(ctx, username, password, token string) (Session, error)
func (g *GameManager) AttachSession(userID UserID, c Colleague) (*Match, error)
func (g *GameManager) DetachSession(userID UserID)

// Queue
func (g *GameManager) Enqueue(userID UserID, tc TimeControl, rated bool) (QueuePosition, error)
func (g *GameManager) Dequeue(userID UserID) error

// Friend rooms
func (g *GameManager) CreateFriendRoom(userID UserID, tc TimeControl, colorPref string, rated bool) (*FriendRoom, error)
func (g *GameManager) JoinFriendRoom(userID UserID, code string) (*Match, error)

// Matches
func (g *GameManager) MatchFor(userID UserID) (*Match, bool)
func (g *GameManager) Stats() Stats   // active matches, queued, uptime
```

### 6.3 Critical sections & lock discipline

| Operation | Lock | Notes |
|---|---|---|
| `Enqueue` | `g.mu.Lock` | insert ticket, then run strategy **snapshot** outside lock? No — strategy reads queue; keep it pure over a copied slice |
| Pairing commit | `g.mu.Lock` | remove both tickets, create match, index users |
| `Stats` | `g.mu.RLock` | must never block on store IO |
| `Authenticate` | none | store has its own pool; does not touch manager state |
| `DetachSession` | `g.mu.RLock` → `match.mu` | grace timer armed inside match |
| `onMatchEnded` | `g.mu.Lock` to unindex, then store tx outside lock | persist failure is logged + retried via outbox |

**Deadlock prevention rule:** store calls are never made while holding `g.mu`. The pattern is
*collect → unlock → persist → relock if needed*.

### 6.4 Queue representation

```go
type Queue struct {
    tc      TimeControl
    tickets []Ticket   // ordered by EnqueuedAt
}
type Ticket struct {
    UserID    UserID
    Rating    int
    EnqueuedAt time.Time
    Rated     bool
    Colleague Colleague  // nil if detached; skipped by matcher
}
```

The sweeper (1 Hz):

1. Drops tickets whose session is gone for > 10 s.
2. Expires friend rooms (TTL 15 min, or on join).
3. Re-evaluates queues in **FIFO order** so the longest waiter gets first pick.
4. Emits `queue_status` per waiting user at most 1 Hz.
5. Fails tickets waiting > 5 min with `error{code:"queue_timeout"}` (configurable).

---

## 7. Matchmaking Strategy

```go
// internal/matchmaking/matchmaking.go
type Pairing struct {
    A, B       Ticket
    Delta      int          // |rating difference|
    Tolerance  int          // tolerance that admitted the pair
    Strategy   string
}

type MatchingStrategy interface {
    Name() string
    // FindMatch returns a pairing for `me` against the waiting pool, or nil.
    // Implementations MUST be pure: no mutation, no IO, deterministic for a given pool.
    FindMatch(me Ticket, pool []Ticket, now time.Time) (*Pairing, error)
}
```

### 7.1 `ScoreBasedMatching`

Algorithm:

```go
func (s *ScoreBasedMatching) FindMatch(me Ticket, pool []Ticket, now time.Time) (*Pairing, error) {
    var best Ticket
    bestDelta, bestTol := math.MaxInt, 0
    found := false

    for _, other := range pool {
        if other.UserID == me.UserID { continue }
        if other.Rated != me.Rated { continue }          // never mix rated/unrated
        d := abs(other.Rating - me.Rating)
        tol := s.Tolerance(now.Sub(other.EnqueuedAt))    // use the longer waiter's tolerance
        if d > tol { continue }
        if !found || d < bestDelta || (d == bestDelta && other.EnqueuedAt.Before(best.EnqueuedAt)) {
            best, bestDelta, bestTol, found = other, d, tol, true
        }
    }
    if !found { return nil, nil }
    return &Pairing{A: me, B: best, Delta: bestDelta, Tolerance: bestTol, Strategy: s.Name()}, nil
}
```

Tolerance expansion (the configurable heart of the strategy):

```
tolerance(wait) = clamp(BASE + STEP * floor(wait / INTERVAL), BASE, MAX)
BASE=100, STEP=50, INTERVAL=5s, MAX=800
```

| Waited | Tolerance |
|---|---|
| 0–4 s | ±100 |
| 5–9 s | ±150 |
| 30 s | ±400 |
| 70 s+ | ±800 |

Rationale: preserves "find a fair game fast" while guaranteeing liveness on small servers.

Determinism & fairness:

- Ties break on **earliest enqueue**, then lexicographic `UserID` — stable across goroutine
  scheduling (`sort.Slice` is not stable; use `sort.SliceStable` or explicit comparator).
- The matcher considers **both** directions (A's view and B's view) because tolerance depends on
  the longer waiter; the manager calls `FindMatch` only for the head of the queue and lets the
  pairing be symmetric.
- Unit tests use a table of `(pool, now, wantPair)` cases including: exact tie, no match within
  tolerance, rated/unrated separation, self-exclusion, longest-waiter priority, and a
  1000-ticket pool benchmark (< 200 µs, O(n) scan).

### 7.2 `FriendCodeMatching`

Friend rooms bypass the rating tolerance entirely: joining a valid room creates a match directly.
`FriendCodeMatching` exists for interface uniformity and to satisfy the "room code is itself a
strategy" requirement:

```go
func (f *FriendCodeMatching) FindMatch(me Ticket, pool []Ticket, now time.Time) (*Pairing, error) {
    return nil, ErrStrategyRequiresRoom   // resolved by GameManager.JoinFriendRoom
}
```

The manager's `JoinFriendRoom` path:

1. Normalize code (uppercase, strip `-`/spaces, Crockford aliases `O→0`, `I/L→1`).
2. `g.mu.Lock`; look up room; check expiry, capacity (2), self-join.
3. Remove room, create `Match` (rated flag from the room creator), index both users.
4. Emit `friend_room_joined` then `match_found` to each side.
5. Empty or expired rooms are GC'd by the sweeper.

Room codes: 6 chars from `CrockfordBase32` excluding ambiguous glyphs, `crypto/rand`, retry on
collision (max 5). Entropy ≈ 30 bits → brute force mitigated by per-IP rate limiting on
`join_friend_room` (5/min).

---

## 8. WebSocket Transport

### 8.1 Upgrade

```go
var upgrader = websocket.Upgrader{
    ReadBufferSize:  4096,
    WriteBufferSize: 4096,
    Subprotocols:    []string{"chess.v1"},
    CheckOrigin:     originCheck(cfg),
}
```

Endpoint: `GET /ws` (HTTP upgrade). `GET /healthz` and `GET /metrics` remain plain HTTP.
`http.Server` with `ReadHeaderTimeout: 5s`, no write timeout on the upgraded conn (managed per-write
via `SetWriteDeadline`).

### 8.2 Session

```go
type Session struct {
    conn    *websocket.Conn
    manager *match.GameManager
    log     *slog.Logger

    userID  match.UserID   // set after auth
    out     chan []byte    // capacity 128
    closeOnce sync.Once
    done    chan struct{}
    rl      *RateLimiter

    // Colleague implementation
    color chess.Color
    matchID match.MatchID
}
```

Lifecycle:

```
upgrade → newSession → go writePump → readPump (blocking)
readPump:
    setReadLimit(8 KiB)
    setReadDeadline(10s) until auth; 60s after (refreshed on every pump/pong)
    for { ReadMessage → decode → validate → route }
    on exit: manager.DetachSession, close(out), conn.Close()

writePump:
    ticker 20s → ping
    for { select out / done / ticker } → write with 5s deadline
    on write error → trigger close
```

- `enqueue` is non-blocking: `select { case s.out <- b: default: s.dropAndClose() }`. A client that
  cannot keep up with ≤ 6 KiB snapshots at human move rates is misbehaving or dead.
- Writes are serialized by the single writer goroutine, satisfying `gorilla/websocket`'s contract.
- `SetReadLimit` + `SetWriteDeadline` on **every** write path.

### 8.3 Router

```go
func (s *Session) route(env protocol.Envelope) {
    switch env.Type {
    case "auth":               s.handleAuth(env)
    case "queue_join":         s.requireAuth(env, s.handleQueueJoin)
    case "queue_leave":        ...
    case "create_friend_room": ...
    case "join_friend_room":   ...
    case "make_move":          ...
    case "send_chat":          ...
    case "resign":             ...
    case "resume_match":       ...
    case "ping":               s.reply("pong", ...)
    default:
        s.sendError("bad_request", "unknown message type", env.ID, false)
    }
}
```

`requireAuth` centralizes the unauthorized guard. The router performs **no** game logic: it
unmarshals the typed payload, calls a single manager/match method, and translates the error into
an `error` event.

Error mapping is a table (`protocol.MapEngineError`):

| Engine/match error | Wire code |
|---|---|
| `chess.ErrIllegalMove`, `ErrNoPiece`, … | `illegal_move` |
| `match.ErrNotYourTurn` | `not_your_turn` |
| `match.ErrMatchNotActive` / `ErrMatchOver` | `match_over` |
| `match.ErrNotInMatch` | `unauthorized` |
| `match.ErrChatRateLimited` | `chat_rate_limited` |
| `store.ErrNotFound` | `match_not_found` |
| anything else | `internal` (logged with stack, never sent) |

### 8.4 Auth details

`auth` with username only creates the user (dev-friendly, documented in README as "dev auth").
Passwords are optional; if set, Argon2id verification is required thereafter. Token path validates
HMAC + expiry + revocation table. On success:

- create/attach session, load rating,
- if `userIndex[userID]` has a live match → send `board_state_sync` immediately (auto-resume),
- otherwise send `auth_ok` with server stats.

Reconnect: `resume_match{match_id}` only succeeds if `match.players[color].UserID == userID` and the
grace window is open; it re-binds the `Colleague` and replays chat history + full board sync.

### 8.5 Disconnect matrix

| Event | Grace | Clock | Result |
|---|---|---|---|
| Socket drop, match in progress | 30 s | paused for the disconnected side while on move | `opponent_disconnected` to peer |
| Reconnect within grace | — | resumes, increment preserved | `board_state_sync` + chat backfill |
| Grace expiry | 30 s | stopped | `GameOver{reason:abandonment}` + penalty |
| Explicit `resign` | none | stopped | `GameOver{reason:resignation}` |
| Server shutdown | 10 s drain | paused | `server_notice` then `GameOver{reason:abort}` |
| Disconnect in lobby/queue | — | n/a | ticket removed, room owner's room deleted |

Idempotency cache: `Match.idem` stores `(msg_id → serialized reply)` for 32 entries per player; a
duplicate `make_move` returns the cached event instead of double-applying.

---

## 9. Persistence (SQLite)

```sql
-- 0001_init.sql
CREATE TABLE users (
  id            TEXT PRIMARY KEY,
  username      TEXT NOT NULL UNIQUE COLLATE NOCASE,
  password_hash TEXT,                      -- NULL = dev/token-only account
  rating        INTEGER NOT NULL DEFAULT 1200,
  games_played  INTEGER NOT NULL DEFAULT 0,
  wins INTEGER NOT NULL DEFAULT 0,
  losses INTEGER NOT NULL DEFAULT 0,
  draws INTEGER NOT NULL DEFAULT 0,
  created_at    TEXT NOT NULL
);
CREATE TABLE sessions (
  jti        TEXT PRIMARY KEY,
  user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  expires_at TEXT NOT NULL,
  revoked    INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE matches (
  id          TEXT PRIMARY KEY,
  white_id    TEXT NOT NULL REFERENCES users(id),
  black_id    TEXT NOT NULL REFERENCES users(id),
  rated       INTEGER NOT NULL,
  initial_ms  INTEGER NOT NULL,
  increment_ms INTEGER NOT NULL,
  result      TEXT NOT NULL,               -- white_win | black_win | draw | aborted
  reason      TEXT NOT NULL,
  final_fen   TEXT NOT NULL,
  pgn         TEXT NOT NULL,
  started_at  TEXT NOT NULL,
  ended_at    TEXT NOT NULL
);
CREATE TABLE moves (
  match_id TEXT NOT NULL REFERENCES matches(id) ON DELETE CASCADE,
  ply      INTEGER NOT NULL,
  san      TEXT NOT NULL,
  uci      TEXT NOT NULL,
  ms_spent INTEGER NOT NULL,
  PRIMARY KEY (match_id, ply)
);
CREATE TABLE rating_history (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  user_id TEXT NOT NULL REFERENCES users(id),
  match_id TEXT NOT NULL REFERENCES matches(id),
  before INTEGER NOT NULL, after INTEGER NOT NULL, delta INTEGER NOT NULL,
  at TEXT NOT NULL
);
CREATE INDEX idx_matches_white ON matches(white_id, ended_at DESC);
CREATE INDEX idx_matches_black ON matches(black_id, ended_at DESC);
```

Driver: `modernc.org/sqlite` (pure Go, no cgo — simplifies cross-compilation and Docker).

Connection settings: `file:chess.db?_pragma=busy_timeout(5000)&_pragma=journal_mode(WAL)&_pragma=foreign_keys(1)`,
`db.SetMaxOpenConns(1)` for writes + a read pool of 4 (or `MaxOpenConns(8)` with WAL and
`busy_timeout`; chosen at TICKET-08 with a concurrency test).

`RecordResult` is a single `BEGIN IMMEDIATE` transaction: insert match, insert moves, update both
ratings, insert two `rating_history` rows, bump counters. On error: roll back and mark the match
`pending_persist` in memory; the manager's outbox retries with exponential backoff (max 5 min).
A crash between game end and persist loses at most one game — documented and accepted (a durable
pre-write of the result row happens before rating updates).

---

## 10. Observability

- `slog` JSON in prod, `TextHandler` in dev; fields `match_id`, `user_id`, `event`, `duration_ms`.
- `/healthz` → `{"status":"ok","matches":N,"queued":M,"db":"ok"}` (DB ping with 500 ms timeout).
- `/metrics` (Prometheus text, hand-rolled in v1): `chess_active_matches`, `chess_queued_users`,
  `chess_moves_total`, `chess_chat_messages_total`, `chess_ws_connections`, `chess_ws_dropped_total`,
  `chess_match_duration_seconds` (histogram buckets).
- Panic recovery middleware per session: log stack, close `1011`, increment counter.

---

## 11. Test Plan

| Layer | Tests |
|---|---|
| `elo_test.go` | 20 table cases incl. K tiers, symmetry (`deltaA + deltaB ∈ {-1,0,1}`), floor |
| `clock_test.go` | fake clock: increment math, timeout at exactly 0, pause/resume |
| `match_test.go` | turn deque, illegal move leaves state untouched, promotion, checkmate ends game, idempotent replay, resignation, chat isolation |
| `mediator_test.go` | chat only to participants, seq monotonic, sanitization, rate limit, 500-rune clamp, system messages |
| `score_based_test.go` | tolerance table, rated/unrated split, longest waiter, determinism, benchmark |
| `manager_test.go` | concurrent enqueue (100 goroutines) → exactly ⌊n/2⌋ matches, no duplicate users, counter monotonic, friend room collisions, sweeper expiry |
| `ws_session_test.go` | `httptest` + `websocket.Dialer`: auth timeout, oversized frame close, rate limit, unknown type, reconnect within grace |
| `store_test.go` | migrations idempotent, result tx atomicity, rollback on injected error, rating history |

Race detector is mandatory in CI: `go test -race ./...`.

---

## 12. Traceability

| Reference pattern | Implementation |
|---|---|
| Singleton `GameManager` with `activeMatches`, `waitingUsers`, `friendRooms`, `matchCounter` | §6 |
| Strategy `MatchingStrategy` / `ScoreBasedMatching` | §7 |
| Mediator `ChatMediator` / `Colleague` | §5 |
| Turn deque `[WHITE, BLACK]` | §4.2 |
| `GameStatus` WAITING/IN_PROGRESS/COMPLETED/ABORTED | §4.1 |
| `quitGame` rating penalty | §4.5 |
| `endGame` rating adjustments | §4.5, §9 |
