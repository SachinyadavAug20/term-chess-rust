# 00 — System Architecture & Wire Protocol

> Status: **Approved design baseline** · Owner: Systems Architecture · Applies to: `TICKET-01` … `TICKET-20`
>
> This document is normative. Any deviation during implementation must be recorded as an
> addendum at the bottom of this file in the same commit that introduces the deviation.

---

## 1. Purpose & Scope

`chess` is a **terminal-native, multiplayer chess platform**. It is deliberately *not* a web app
with a TUI skin: the server is authoritative and headless, the client is a pure renderer of
server state plus a thin optimistic overlay for cursor/highlight feedback.

In scope for v1.0:

| Capability | Description |
|---|---|
| Quick match | Elo-proximity matchmaking with dynamic tolerance expansion |
| Friend rooms | 6-character invite codes, private lobbies, no rating impact flag |
| Real-time chat | Per-match mediated chat, isolated to participants (+ optional spectators) |
| Full rules | Legal move generation, check/checkmate/stalemate, castling, en passant, promotion, 50-move, threefold |
| Ratings | Elo with K-factor tiers, persisted per user per time control |
| Resilience | Reconnect window, resignation, abandonment penalty |
| TUI | Ratatui board, SAN/LAN history, captured tray, chat pane, vim + algebraic input |

Out of scope for v1.0 (tracked in §10): tournaments, engine bots, PGN export/import, variants
(Chess960), spectating beyond read-only chat, mobile clients, TLS termination inside the binary.

---

## 2. System Context

```mermaid
graph TB
    subgraph Clients["Terminal clients (Rust)"]
        C1["termchess #1<br/>ratatui + crossterm<br/>TEA state loop"]
        C2["termchess #2<br/>ratatui + crossterm<br/>TEA state loop"]
        C3["termchess #N"]
    end

    subgraph Server["chessd (Go, authoritative)"]
        WS["transport/ws<br/>Session read/write pumps<br/>auth · rate-limit · ping/pong"]
        RT["Message Router<br/>ClientMessage → handler"]
        GM["match.GameManager<br/>singleton orchestrator<br/>RWMutex-guarded registry"]
        MM["matchmaking<br/>Strategy interface<br/>ScoreBased · FriendCode"]
        MT["match.Match<br/>ChatMediator impl<br/>turn deque · clock · history"]
        EN["chess.StandardRules<br/>pure engine<br/>no IO, no goroutines"]
        ST["store.Store (SQLite)<br/>users · ratings · matches<br/>moves · tokens"]
        OBS["observability<br/>slog · /healthz · /metrics"]
    end

    C1 -- "WSS/WS · JSON v1" --> WS
    C2 -- "WSS/WS · JSON v1" --> WS
    C3 -- "WSS/WS · JSON v1" --> WS
    WS --> RT
    RT --> GM
    GM --> MM
    GM --> MT
    GM --> ST
    MT --> EN
    GM --> OBS
    MT -- "colleague events<br/>(BoardStateSync, ChatBroadcast, GameOver)" --> WS
```

**Invariant:** the engine (`internal/chess`) never imports `net`, `database/sql`, `time`-based
scheduling, or any package that performs IO. It is a deterministic function of
`(Board, Move)` → `(Board, Result)`. This is what makes perft and property testing possible.

---

## 3. Component Responsibilities

| Component | Package | Owns | Must never |
|---|---|---|---|
| Rules engine | `internal/chess` | Board mutation, legality, SAN, draw detection | Block, log to stdout, read config |
| Match | `internal/match` (`match.go`, `mediator.go`) | Turn order, clocks, move history, chat history, result computation | Message the socket directly (it emits via `Colleague`) |
| GameManager | `internal/match` (`manager.go`) | Registries, counters, room codes, queue, lifecycle transitions | Parse JSON, hold `*websocket.Conn` |
| Matchmaking | `internal/matchmaking` | Pair selection policy | Mutate registries (returns a `Pairing`, manager applies it) |
| Store | `internal/store` | Durable users/ratings/matches/moves | Contain chess rules |
| Transport | `internal/transport/ws` | Socket lifecycle, framing, auth, rate limits, routing | Contain game rules |
| Protocol | `internal/protocol` | Wire structs, codec, validation | Contain business logic |
| TUI | `client/src` | Rendering, input, local view state | Decide game outcomes |

Dependency direction is strictly inward:

```
transport/ws  →  protocol
      │              │
      ▼              ▼
   match  ──────►  chess
      │
      ▼
   store
```

`chess` imports nothing from the project except `errors`/`fmt`. `match` imports `chess`,
`matchmaking`, `store` (interfaces only). `transport/ws` imports `protocol` and `match`.
No cycles.

---

## 4. Concurrency Model

### 4.1 Go: goroutine topology

```
main
 ├─ http.Server (ServeHTTP)                     ← accepts upgrade requests
 │    └─ goroutine per connection: readPump      ← single reader per socket
 │         └─ goroutine per connection: writePump ← single writer per socket
 ├─ goroutine per active match: clockTicker      ← 1 Hz, stops on COMPLETED/ABORTED
 ├─ goroutine: GameManager.queueSweeper         ← 1 Hz, tolerance broadcast / timeout
 └─ goroutine: janitor                          ← expired friend rooms, stale sessions
```

Rules:

1. **One reader, one writer per WebSocket.** `gorilla/websocket` forbids concurrent writes.
   All outbound frames funnel through `Session.enqueue(event)` → buffered channel → `writePump`.
2. **No goroutine holds `GameManager.mu` while calling into a socket.** Sends are enqueued
   (`select` with `default` → drop-and-disconnect on overflow), never blocking.
3. **Lock ordering is total and enforced:** `manager.mu` → `match.mu` → `session.writeMu`.
   A function that must call upward releases first and re-acquires; document every such site
   with `// LOCK ORDER:`.
4. **Engine state is never shared.** Each `Match` owns an exclusive `*chess.Game`. Callers
   receive immutable snapshots (`chess.Snapshot`) for serialization.
5. **Idempotency:** every client message carries an `id`; `Match` keeps the last 32
   `(msg_id, reply_event)` pairs per player and replays on duplicate (network retries after
   reconnect). This prevents double moves on flaky links.

### 4.2 Rust: task topology

```
main thread          → crossterm event reader + ratatui draw loop (16 ms tick budget)
tokio runtime        → ws_task (connect, read loop, write loop, reconnect backoff)
                     → outbound mpsc::UnboundedSender<ClientMessage>
                     ← inbound  mpsc::UnboundedSender<NetEvent> (ServerEvent | Disconnected)
ui thread            → recv_timeout on inbound channel, folds into Model via update()
```

The TUI never `.await`s. The network task never touches the `Model`. The only shared state is
the two `mpsc` channels plus an `Arc<AtomicBool>` shutdown flag.

---

## 5. Reference Flows

### 5.1 Quick match (score-based)

```mermaid
sequenceDiagram
    autonumber
    participant A as Client A (1200)
    participant B as Client B (1265)
    participant S as Session (ws)
    participant G as GameManager
    participant M as Strategy
    participant T as Match

    A->>S: Auth{username, token?}
    S->>G: Authenticate() → user_id, rating
    S-->>A: AuthOk{user, server_stats}
    A->>S: QueueJoin{time_control:"10+0"}
    S->>G: Enqueue(user, tc)
    G->>M: FindMatch(user, waiting[tc])
    M-->>G: nil (queue size 1)
    G-->>A: QueueStatus{position:1, tolerance:100}
    B->>S: Auth{...}
    B->>S: QueueJoin{time_control:"10+0"}
    G->>M: FindMatch(B, waiting)
    M-->>G: Pairing{A,B,delta:65}
    G->>T: NewMatch(A,B, tc)  // status IN_PROGRESS
    G->>G: activeMatches[m1]=T; matchCounter++
    G-->>A: MatchFound{match_id,color:WHITE,opponent}
    G-->>B: MatchFound{match_id,color:BLACK,opponent}
    T-->>A: BoardStateSync{fen, turn, legal_moves…}
    T-->>B: BoardStateSync{fen, turn, legal_moves…}
```

### 5.2 Move + chat (Mediator routing)

```mermaid
sequenceDiagram
    autonumber
    participant A as Client A (White)
    participant S as Session
    participant G as GameManager
    participant T as Match (ChatMediator)
    participant E as StandardRules
    participant B as Client B (Black)

    A->>S: MakeMove{from:"e2",to:"e4",id:"c-17"}
    S->>G: Route(A, msg)
    G->>T: Handle(A, msg)          // manager does not validate rules
    T->>T: check turn deque front == A.color
    T->>E: ApplyLegal(board, move)
    alt illegal
        E-->>T: ErrIllegalMove
        T-->>A: Error{code:"illegal_move", msg_id:"c-17"}
    else legal
        E-->>T: newBoard, san:"e4", check:false
        T->>T: append history, flip turn, deduct clock
        T-->>A: BoardStateSync{ply:1, last_move, legal_moves…}
        T-->>B: BoardStateSync{ply:1, last_move, legal_moves…}
    end
    B->>S: SendChat{text:"gl hf"}
    S->>T: SendChat from colleague B
    T->>T: append chatHistory (cap 200)
    T-->>A: ChatBroadcast{from:B, text:"gl hf"}
    T-->>B: ChatBroadcast{from:B, text:"gl hf"}   // echo for local confirmation
```

### 5.3 Resign / disconnect / reconnect

```mermaid
sequenceDiagram
    autonumber
    participant A as Client A
    participant S as Session
    participant G as GameManager
    participant T as Match
    participant D as Store

    A--xS: TCP drop (lid closed)
    S->>G: OnDisconnect(A)
    G->>T: MarkDisconnected(A)
    T-->>T: start 30s grace timer, pause A's clock
    T-->>S: OpponentDisconnected{grace_ms:30000}
    S-->>B: OpponentDisconnected{…}
    Note over A: reconnect within grace
    A->>S: Auth{token} → ResumeMatch{match_id}
    S->>G: Resume(user, match)
    G->>T: Attach(A.session)
    T-->>A: BoardStateSync{full snapshot + chat backfill}
    Note over T: grace expiry
    T->>T: endGame(win=B, reason:"abandonment")
    T->>D: SaveMatch + UpdateRatings(tx)
    T-->>B: GameOver{result, rating_delta, reason}
```

### 5.4 Turn deque semantics

```
deque (front=to-move):
  [WHITE, BLACK]  → white to move
  after white moves: rotate → [BLACK, WHITE]
```

`Match.currentTurn() = deque.Front()`. A move from a `Colleague` whose color ≠ front is rejected
with `Error{code:"not_your_turn"}`. Promotion to `COMPLETED` clears the deque. This mirrors the
C++ reference `std::deque<Color>` and guarantees exactly one mover per ply without a boolean
`isWhiteTurn` flag (which is a common source of desync bugs).

---

## 6. Wire Protocol v1

### 6.1 Transport rules

| Rule | Value |
|---|---|
| Transport | WebSocket over TCP (`ws://` dev, `wss://` prod behind reverse proxy) |
| Subprotocol | `chess.v1` (negotiated; absent header tolerated in dev) |
| Frame type | Text frames only, UTF-8 JSON |
| Max inbound frame | 8 KiB (server closes `1009` beyond) |
| Max outbound batch | 64 KiB; board snapshots are ≤ ~6 KiB |
| Heartbeat | Server `ping` every 20 s, expects `pong`/`ping` within 45 s |
| Auth deadline | 10 s from upgrade to first `auth`, else close `4401` |
| Rate limit | Token bucket: 20 msg/s, burst 40; `send_chat` additionally 3/s |
| Close codes | `1000` normal, `1009` too big, `1011` internal, `4401` unauth, `4429` rate-limited, `4500` banned |

### 6.2 Envelope

Every frame is exactly:

```json
{ "v": 1, "id": "c-000017", "type": "make_move", "ts": 1764500000123, "payload": { } }
```

| Field | Type | Required | Meaning |
|---|---|---|---|
| `v` | int | yes | Protocol major version. Server rejects `≠ 1` with `error{code:"unsupported_version"}`. |
| `id` | string | client→server | Client-correlated request id, `^[A-Za-z0-9_-]{1,64}$`. Echoed in `error.msg_id` and idempotency cache. |
| `type` | string | yes | Snake-case discriminator (see tables). |
| `ts` | int64 | no | Client monotonic-ish millis; ignored by server logic, logged only. |
| `payload` | object | yes (may be `{}`) | Type-specific body. |

Server frames reuse the same envelope; `id` is absent unless echoing a client `id`.

### 6.3 Naming conventions (Go types ↔ wire)

The design documents use PascalCase domain names (`Auth`, `MatchFound`) for readability.
The **wire** discriminator is the snake_case form. Implementations MUST use this mapping:

| Domain type | Go struct | Wire `type` |
|---|---|---|
| `Auth` | `protocol.Auth` | `auth` |
| `QueueJoin` | `protocol.QueueJoin` | `queue_join` |
| `CreateFriendRoom` | `protocol.CreateFriendRoom` | `create_friend_room` |
| `JoinFriendRoom` | `protocol.JoinFriendRoom` | `join_friend_room` |
| `MakeMove` | `protocol.MakeMove` | `make_move` |
| `SendChat` | `protocol.SendChat` | `send_chat` |
| `Resign` | `protocol.Resign` | `resign` |
| `MatchFound` | `protocol.MatchFound` | `match_found` |
| `BoardStateSync` | `protocol.BoardStateSync` | `board_state_sync` |
| `ChatBroadcast` | `protocol.ChatBroadcast` | `chat_broadcast` |
| `GameOver` | `protocol.GameOver` | `game_over` |
| `Error` | `protocol.Error` | `error` |

### 6.4 Client → Server messages

All payloads below are illustrative and normative for field names.

#### `auth`
```json
{ "v":1, "id":"c-1", "type":"auth",
  "payload": { "username":"sachin", "password":null, "token":null, "client":"termchess/0.1.0" } }
```
| Field | Type | Rules |
|---|---|---|
| `username` | string | 3–24 chars `^[a-zA-Z0-9_]+$`; created on first login when no password |
| `password` | string? | Argon2id-hashed; required if the user exists with a password |
| `token` | string? | Previously issued session token; takes precedence over password |
| `client` | string | Free-form telemetry, ≤ 64 chars |

#### `queue_join`
```json
{ "v":1, "id":"c-2", "type":"queue_join",
  "payload": { "time_control": { "initial_ms":600000, "increment_ms":0 } } }
```
Supported presets (server-validated): `600000+0` (10+0), `300000+3000` (5+3), `180000+2000` (3+2).
`rated` defaults to `true`; `queue_join` is idempotent and re-broadcasts `queue_status`.

#### `create_friend_room`
```json
{ "v":1, "id":"c-3", "type":"create_friend_room",
  "payload": { "time_control": { "initial_ms":600000, "increment_ms":0 }, "color_pref":"white", "rated":false } }
```
Response: `friend_room_created { code:"K7Q2M9", expires_at, share_text }`.

#### `join_friend_room`
```json
{ "v":1, "id":"c-4", "type":"join_friend_room", "payload": { "code":"K7Q2M9" } }
```
Errors: `room_not_found`, `room_full`, `room_expired`, `cannot_join_own_room`.

#### `make_move`
```json
{ "v":1, "id":"c-5", "type":"make_move",
  "payload": { "match_id":"m_01J8Z3", "from":"e2", "to":"e4", "promotion":null } }
```
`from`/`to` are algebraic squares (`a1`…`h8`). `promotion` ∈ `q|r|b|n`, required only when a pawn
reaches the last rank. The server **never** trusts a FEN from the client.

#### `send_chat`
```json
{ "v":1, "id":"c-6", "type":"send_chat", "payload": { "match_id":"m_01J8Z3", "text":"gg" } }
```
`text`: 1–500 runes, newlines collapsed to spaces, control chars stripped, ANSI escapes removed.

#### `resign`
```json
{ "v":1, "id":"c-7", "type":"resign", "payload": { "match_id":"m_01J8Z3" } }
```

#### Additional client messages (v1, non-headline)

| `type` | Payload | Purpose |
|---|---|---|
| `queue_leave` | `{}` | Leave matchmaking queue |
| `resume_match` | `{ "match_id" }` | Reattach after reconnect (within grace) |
| `request_draw` | `{ "match_id" }` | Offer draw; opponent gets `draw_offer` |
| `accept_draw` / `decline_draw` | `{ "match_id" }` | Resolve an offer |
| `spectate` | `{ "code" }` | Join a match read-only (v1.1) |
| `ping` | `{}` | App-level liveness; server replies `pong` |

### 6.5 Server → Client events

#### `auth_ok`
```json
{ "v":1, "type":"auth_ok",
  "payload": {
    "user": { "user_id":"u_8f21", "username":"sachin", "rating":1420, "games_played":37, "wins":19, "losses":16, "draws":2 },
    "token": "eyJ…", "token_expires_at": "2026-12-30T11:00:00Z",
    "server": { "version":"0.1.0", "active_matches":12, "queued":4, "uptime_s":9182 }
  } }
```

#### `queue_status`
```json
{ "v":1, "type":"queue_status",
  "payload": { "position":1, "queued":4, "elapsed_ms":6000, "current_tolerance":150, "time_control":{"initial_ms":600000,"increment_ms":0} } }
```
Broadcast at most once per second per queued user.

#### `match_found`
```json
{ "v":1, "type":"match_found",
  "payload": {
    "match_id":"m_01J8Z3QF", "rated":true, "color":"white",
    "you":   { "user_id":"u_8f21","username":"sachin","rating":1420 },
    "opponent": { "user_id":"u_1a44","username":"magnus_fan","rating":1495 },
    "time_control": { "initial_ms":600000, "increment_ms":0 },
    "started_at":"2026-11-30T11:04:12Z"
  } }
```

#### `board_state_sync` (authoritative snapshot; also used for resync)
```json
{ "v":1, "type":"board_state_sync",
  "payload": {
    "match_id":"m_01J8Z3QF",
    "fen":"rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1",
    "turn":"black",
    "status":"in_progress",
    "ply":1,
    "check":false,
    "last_move": { "from":"e2", "to":"e4", "san":"e4", "uci":"e2e4" },
    "legal_moves": ["a7a6","a7a5","b7b6","…"],
    "clocks": { "white_ms":600000, "black_ms":598750, "active":"black", "server_time_ms":1764500652000 },
    "captured": { "white":["p"], "black":[] },
    "history": [ { "ply":1, "san":"e4", "uci":"e2e4", "ms":1250 } ],
    "players": {
      "white": { "user_id":"u_8f21","username":"sachin","rating":1420,"connected":true },
      "black": { "user_id":"u_1a44","username":"magnus_fan","rating":1495,"connected":true }
    },
    "can_draw": true
  } }
```
> Why `legal_moves` on the wire? It keeps the client dumb and eliminates a second chess
> implementation as source of truth. The client may recompute opportunistically for latency
> masking, but MUST discard its computation on the next sync.

#### `chat_broadcast`
```json
{ "v":1, "type":"chat_broadcast",
  "payload": { "match_id":"m_01J8Z3QF", "from":"u_1a44", "from_username":"magnus_fan",
               "text":"gl hf", "seq":3, "at":"2026-11-30T11:04:20Z", "system":false } }
```
`system:true` is used for mediated notices (`"opponent disconnected"`, `"draw offered"`).
`seq` is monotonic per match; the client drops duplicates and can request backfill.

#### `game_over`
```json
{ "v":1, "type":"game_over",
  "payload": {
    "match_id":"m_01J8Z3QF",
    "result":"white_win",
    "reason":"checkmate",
    "winner":"u_8f21",
    "rating_delta": { "white":+12, "black":-12 },
    "new_ratings": { "white":1432, "black":1483 },
    "final_fen":"r1bqkb1r/pppp1Qpp/2n2n2/4p3/2B1P3/8/PPPP1PPP/RNB1K1NR b KQkq - 0 4",
    "pgn":"1. e4 e5 2. Bc4 Nc6 3. Qh5 Nf6 4. Qxf7#",
    "ended_at":"2026-11-30T11:06:02Z"
  } }
```
`result` ∈ `white_win | black_win | draw`. `reason` ∈ `checkmate | stalemate |
insufficient_material | fifty_move | threefold_repetition | resignation | timeout |
abandonment | agreement | abort`.

#### `error`
```json
{ "v":1, "type":"error",
  "payload": { "code":"illegal_move", "message":"bishop cannot move that way", "msg_id":"c-5", "fatal":false } }
```

#### Remaining server events

| `type` | Payload highlights | Notes |
|---|---|---|
| `friend_room_created` | `code`, `expires_at`, `share_text`, `time_control` | One active room per user |
| `friend_room_joined` | `code`, `opponent` | Followed immediately by `match_found` |
| `move_applied` | `san`, `uci`, `ply`, `clock_after` | Optional latency optimization; sync remains authority |
| `opponent_disconnected` | `grace_ms`, `deadline` | Clock paused for the disconnected player |
| `opponent_reconnected` | `user_id` | — |
| `draw_offer` | `from`, `expires_in_ms` | Auto-declines after 30 s |
| `server_notice` | `level`, `text` | Maintenance/shutdown broadcast |
| `pong` | `echo_ts` | Reply to `ping` |

### 6.6 Error code registry

| Code | HTTP-ish class | Client behavior |
|---|---|---|
| `unsupported_version` | protocol | Show "update client"; disconnect |
| `bad_request` | protocol | Log + surface in status bar |
| `unauthorized` | auth | Return to connect screen |
| `username_taken` / `bad_credentials` | auth | Inline form error, retry |
| `rate_limited` | transport | Backoff; do not auto-retry chat |
| `not_in_queue` / `already_queued` | matchmaking | Idempotent reconcile |
| `room_not_found` / `room_full` / `room_expired` | lobby | Inline room-code error |
| `match_not_found` / `match_over` | match | Force lobby return + resync |
| `not_your_turn` | match | Optimistic rollback of local move |
| `illegal_move` | match | Rollback + red flash on destination square |
| `clock_expired` | match | Await `game_over` |
| `chat_too_long` / `chat_rate_limited` | chat | Trim, throttle |
| `internal` | server | Generic toast; never leak stack traces |

### 6.7 Versioning & compatibility

- `v` is the **major** version. Minor additions (new optional payload fields, new event types)
  do not bump it. Clients MUST ignore unknown fields *and* unknown `type` values.
- Removing/renaming a field, changing a semantic, or changing a default requires `v: 2` and a
  dual-stack server window (accept `v:1` and `v:2` during rollout).
- Every event struct in Go and Rust carries `#[serde(default)]` / `json:",omitempty"` discipline
  so additive changes are non-breaking in both directions.
- Golden fixtures live in `protocol/fixtures/*.json` and are asserted by
  `go test ./internal/protocol` and `cargo test -p termchess protocol_conformance`.

### 6.8 Protocol conformance fixtures (required by TICKET-02)

```
protocol/
├── README.md
├── v1.schema.json           # JSON Schema (draft 2020-12) for envelope + payloads
├── fixtures/
│   ├── auth.request.json
│   ├── auth_ok.response.json
│   ├── make_move.request.json
│   ├── board_state_sync.response.json
│   ├── chat_broadcast.response.json
│   └── game_over.response.json
└── examples/session.md      # annotated happy-path transcript
```

---

## 7. Repository Layout

Two top-level folders, deliberately kept apart:

```
workspace/
├── plans/                     # design docs + tickets (authoring copy; NOT the app repo)
└── project/                   # ← git repository root (README.md, all source)
```

The **project** repository is what ships, builds, and deploys. The **plans** folder is the
architecture of record and is mirrored read-only into `project/docs/plans/` at every milestone so
reviewers and future contributors can read the design without leaving the repo.

```
project/                       # git repo root — README.md lives here
├── README.md
├── Makefile                   # make dev|test|lint|build|e2e|release
├── .gitignore
├── .editorconfig
├── .golangci.yml
├── rust-toolchain.toml
├── dist-workspace.toml        # cargo-dist config (TICKET-18)
├── flake.nix                  # nix run / nix build (TICKET-19)
├── Dockerfile                 # distroless server image (TICKET-17)
├── .github/workflows/
│   ├── ci.yml
│   └── release.yml            # tag-triggered cargo-dist + image publish
├── docs/
│   ├── plans/                 # mirrored snapshot of ../../plans
│   ├── perf.md
│   └── assets/                # asciinema casts, screenshots
├── protocol/                  # versioned wire contract + fixtures
├── deploy/
│   ├── fly/fly.toml           # bom (Mumbai), volume, health checks, force_https
│   ├── railway/railway.json   # healthcheck + restart policy
│   └── smoke/smoke.sh         # post-deploy verification script
├── server/
│   ├── go.mod                 # module github.com/termchess/chess/server
│   ├── go.sum
│   ├── cmd/chessd/main.go
│   ├── internal/
│   │   ├── chess/             # board.go, piece.go, piece_factory.go, move.go,
│   │   │                      # position.go, movegen.go, rules.go, san.go, game.go, fen.go
│   │   ├── matchmaking/       # matchmaking.go, score_based.go, friend_code.go
│   │   ├── match/             # manager.go, match.go, mediator.go, clock.go, elo.go
│   │   ├── protocol/          # client_msg.go, server_event.go, codec.go, errors.go
│   │   ├── transport/ws/      # server.go, session.go, router.go, ratelimit.go
│   │   ├── gateway/           # optional SSH gateway (TICKET-20)
│   │   ├── store/             # store.go, sqlite.go, migrations/*.sql
│   │   └── config/            # config.go
│   └── test/
│       ├── e2e/               # real server + headless clients
│       └── testdata/perft/
└── client/
    ├── Cargo.toml             # package termchess (binary + dist metadata)
    ├── build.rs               # bakes DEFAULT_SERVER_URL at compile time
    ├── src/
    │   ├── main.rs            # clap CLI, terminal guard
    │   ├── app.rs             # TEA runtime loop
    │   ├── model.rs           # Model, screens, focus state
    │   ├── message.rs         # Message enum (UI + Net)
    │   ├── update.rs          # pure reducer
    │   ├── view.rs            # top-level layout dispatch
    │   ├── config.rs          # CLI/env/baked-default precedence
    │   ├── protocol/mod.rs    # serde mirrors of protocol/v1
    │   ├── net/ws.rs          # tokio task, reconnect, channels
    │   ├── chess/board.rs     # render-side board + SAN parse helpers
    │   └── ui/                # lobby.rs, board.rs, chat.rs, history.rs,
    │                          # status.rs, help.rs, theme.rs, widgets.rs
    └── tests/                 # update/parser/snapshot tests
```

---

## 8. Configuration

| Env var | Default | Used by |
|---|---|---|
| `TERMCHESS_ADDR` | `127.0.0.1:8080` | HTTP/WS listener |
| `TERMCHESS_DB` | `./chess.db` | SQLite path (`file:…?_fk=1&_journal_mode=WAL`) |
| `TERMCHESS_LOG_LEVEL` | `info` | `slog` level |
| `TERMCHESS_AUTH_SECRET` | *(required in prod)* | HMAC session tokens; startup fails if empty and `TERMCHESS_ENV=prod` |
| `TERMCHESS_QUEUE_TICK_MS` | `1000` | Matchmaking sweep cadence |
| `TERMCHESS_DISCONNECT_GRACE_MS` | `30000` | Reconnect window |
| `TERMCHESS_MAX_MATCHES` | `10000` | Admission guard |
| `TERMCHESS_ALLOWED_ORIGIN` | `*` | WS `CheckOrigin` in dev; exact origin in prod |

Client config resolution (highest wins):

1. `--server <url>` CLI flag
2. `TERMCHESS_SERVER` env var
3. `DEFAULT_SERVER_URL` baked at compile time (`build.rs`, overridable via `TERMCHESS_DEFAULT_SERVER_URL` at build time)
4. `ws://127.0.0.1:8080/ws` (last-resort local fallback)

Also: `TERMCHESS_USERNAME`, `TERMCHESS_TOKEN_FILE` (`~/.config/termchess/session.json`, mode `0600`),
`TERMCHESS_COLOR` (`auto|always|never`), `TERMCHESS_ASCII` (`0|1`).

> Legacy `CHESS_*` variables are accepted as deprecated aliases in v0.x and removed in v1.0.
> The canonical prefix is `TERMCHESS_`.

---

## 9. Security & Abuse Posture (v1)

- No plaintext passwords: Argon2id (`t=3, m=64MiB, p=4`), constant-time compare.
- Session tokens: HMAC-SHA256 over `{user_id, exp, jti}`, 30-day expiry, revocable via `jti` table.
- Chat: length cap, control/ANSI stripping, per-socket rate limit, per-match broadcast only.
  No HTML/Markdown rendering on the wire — the TUI renders raw text, so injection is inert.
- Origin check on upgrade; `Sec-WebSocket-Protocol` negotiated.
- All move legality is server-side; client input is untrusted and idempotency-cached.
- SQL exclusively via prepared statements; migrations embedded with `embed.FS`.
- DoS guards: 8 KiB frame cap, per-IP connection cap (32), admission control on matches,
  bounded outbound queues (drop slow consumers rather than growing memory).
- TLS terminates at the hosting edge (Fly.io / Railway) or a reverse proxy (Caddy/nginx); the app
  only ever sees `X-Forwarded-Proto`. Runbook: `plans/05-deployment-and-distribution.md` §4.
- Secrets (`TERMCHESS_AUTH_SECRET`) are injected by the platform secret store, never baked into the
  image; rotation procedure documented in `plans/05` §9.

---

## 10. Deferred / Future Work

`chess960` variants · PGN import/export · bot opponents (Stockfish bridge) ·
tournament brackets · rated time-control ladders · spectator mode with delayed feed ·
web client reusing the same protocol · Redis-backed multi-node GameManager sharding.

---

## 11. Traceability

| Section | Implemented by |
|---|---|
| §2–§5 topology, flows | TICKET-03, 09, 10 |
| §6 protocol | TICKET-02 (contract), 10 (transport), 11–14 (client) |
| §7 layout | TICKET-01, 17–19 |
| §8 config | TICKET-03, 11 (client precedence) |
| §9 security | TICKET-08, 10, 17 |
| Deployment & distribution | TICKET-17–20, `plans/05` |
