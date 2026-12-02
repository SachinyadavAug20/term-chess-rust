# 06 — Champion Bots & Legend Personas

> Status: **Approved design** · Tickets: `TICKET-21` … `TICKET-25`
> Audience: implementing agents and engineers
> Design of record: `plans/00` … `plans/03`; deployment runbook: `plans/05`.

---

## 0. How to Use This Document

Read `plans/00` → `plans/03` before touching code. This design adds **one** new external
dependency surface: none. Every new package lives under `server/internal/bot/` and is wired into
`server/internal/match/` only through interfaces that already exist (`Colleague`, `ChatMediator`).
No existing `if isBot` special-casing is permitted in `Match`.

Paths are shown from the workspace root: `project/…` is a file in the repository,
`plans/…` is this authoring copy.

---

## 1. Goals & Non-Goals

### Goals

| # | Goal |
|---|------|
| G1 | When the Quick Match queue finds no human opponent within `TERMCHESS_BOT_FALLBACK_MS` (default `12000` ms), the player is offered or auto-paired with a Legend Bot matched to their rating. |
| G2 | A Lobby menu item (`Play vs Legend`) lets a player start a bot game immediately against any Champion with a chosen colour/difficulty. |
| G3 | `Match` never knows it is playing a bot: `BotColleague` implements the existing `Colleague` interface and is a normal participant in `ChatMediator`. |
| G4 | Six Champion personalities (Tal, Karpov, Fischer, Carlsen, Anand, Morphy) with pluggable evaluation weights, opening books, think-time pacing, and in-character chat quips. |
| G5 | Bot matches default to **unrated** (`rated: false`, `is_bot: true`) so human ladder Elo cannot be farmed. |
| G6 | Bounded CPU/memory: bot searches run under a time/depth budget, a shared `context.Context` that is cancelled on resign/disconnect/timeout/shutdown, and a worker semaphore capping concurrent searches. |
| G7 | Zero goroutine leaks under `-race` + `goleak`; full human-vs-Legend games complete over WebSockets in `make e2e`. |

### Non-Goals

- **No NNUE / neural networks.** Evaluation is hand-tuned centipawn weights + piece-square tables.
- **No opening-book learning.** Books are static 3–6 ply ECO lines per personality.
- **No cross-game bot state.** Each bot game is independent; bots do not remember opponents.
- **No rated bot games by default.** A `rated: true` bot match requires an explicit operator flag.

---

## 2. Architecture

### 2.1 Component diagram

```mermaid
graph TD
    subgraph GM["GameManager (server/internal/match/manager.go)"]
        Q[Quick Match queue]
        FR[Friend rooms]
        UI[User index]
        FALL[Bot fallback timer<br/>TERMCHESS_BOT_FALLBACK_MS]
    end

    subgraph Match["Match (server/internal/match/match.go)"]
        DEQ[Turn deque White/Black]
        CLK[Fischer clocks]
        MED[ChatMediator]
        STAT[GameStatus]
    end

    subgraph Bot["bot package (server/internal/bot/)"]
        BC[BotColleague implements Colleague<br/>UserID, Color, Deliver]
        PER[Personality registry<br/>Tal, Karpov, Fischer, Carlsen, Anand, Morphy]
        ENG[bot/engine<br/>Negamax α-β + quiescence + ID]
        WK[Chat quips<br/>rate-limited, in-character]
    end

    subgraph WS["WS transport (server/internal/transport/ws)"]
        S[Session]
        R[Router]
    end

    Q -- "timeout, no human" --> FALL
    FALL -- "create bot match" --> GM
    GM -- "BotColleague as Colleague" --> Match
    Match -- "Deliver(board_state_sync)" --> BC
    BC -- "ApplyMove(uci)" --> Match
    Match -- "SendMessage(chat)" --> MED
    MED -- "quip" --> BC
    BC -- "Deliver(chat_broadcast)" --> S
    S -- "ws frame" --> R
    R -- "make_move / resign" --> Match
    PER -- "EvalWeights + OpeningBook" --> ENG
    ENG -- "best UCI + think ms" --> BC
```

### 2.2 Data-flow for an empty-queue fallback

1. `GameManager` enqueues the player; `startAbandonmentTimer` (existing) is replaced/augmented by `startBotFallbackTimer(m, timeoutMS)`.
2. At `TERMCHESS_BOT_FALLBACK_MS` with no human match found, `GameManager` synthesizes a `BotColleague` whose `UserID` is `bot:<legend_id>` and whose `Color` is the opposite of the human.
3. `GameManager` forms the `Match` with the human and `BotColleague` as the two `Colleague`s, exactly as it would for two humans.
4. `Match` emits `match_found{opponent:{is_bot:true, legend_id, style_tag}}` to both participants.
5. On the human's turn, `Match.ApplyMove` runs normally. On the bot's turn, `Match.Deliver(board_state_sync)` reaches `BotColleague`, which spawns (or reuses) a search goroutine under `bot/engine` with the selected `Personality` and a `context.WithTimeout`/`context.WithCancel`.
6. The engine returns a UCI move; `BotColleague` calls `Match.ApplyMove(uci)` like any human. After the move, `BotColleague` may emit a rate-limited in-character quip through `ChatMediator`.
7. On resign/disconnect/timeout/`GameManager.Shutdown(ctx)`, the search `context` is cancelled and the goroutine is joined before `Shutdown` returns.

### 2.3 Boundaries preserved (no boundary violations)

| Boundary | How it is respected |
|---|------|
| `server/internal/chess` is 100% pure | `bot/engine` imports only `chess` (read-only FEN/position/legal moves); no `net`, `database/sql`, `os`, `log`, or `time.Now()`. Clocks come from an injected `now func() time.Time`. |
| `Match` has no bot special-casing | `BotColleague` satisfies `Colleague`; `Match` treats it identically to a human session. |
| `update.rs` performs no IO; `ui/*` never mutates `Model` | Unchanged — TUI is a pure TEA consumer of new additive server events. |
| `GameManager` lock discipline | Store is never called while `manager.mu` is held (existing fake-store assertion extended to bot matches). |

---

## 3. Data Structures

All types live in `project/server/internal/bot/` unless noted.

### 3.1 `Personality` and `EvalWeights`

```go
// Personality is a pluggable Champion style. All fields are pure data;
// zero dependencies on net/db/os/time.Now().
type Personality struct {
    ID       string   // "tal", "karpov", "fischer", "carlsen", "anand", "morphy"
    Name     string   // "Mikhail Tal", ...
    Tag      string   // "The Magician from Riga", ...
    Opening  OpeningBookID
    Weights  EvalWeights
    // Search budget scaled by the human's rating (centipawn units).
    DepthMin int      // plies (floor)
    DepthMax int      // plies (ceiling)
    ThinkMs  int      // target think time per move (ms)
    NoiseCP  int      // centipawn noise added before softmax (0 = deterministic)
}

// EvalWeights drive the static evaluation and move ordering.
// Positive = good for side to move; centipawns.
type EvalWeights struct {
    Material       int // piece values (P=100,N=320,B=330,R=500,Q=900)
    KingSafety     int // king attack / shelter
    PieceActivity  int // mobility + outposts
    PawnStructure  int // doubled/isolated/passed pawns
    BishopPair     int
    OpenFiles      int // rook on open/semi-open file
    Prophylaxis    int // suppress opponent mobility / strong squares
    EndgameKing    int // king activity in endgame
    PassedPawn     int // passed pawn advancement
    Tempo          int // small tempo bonus
}
```

### 3.2 `OpeningBook`

```go
// OpeningBook is a small static ECO line per personality (3–6 ply).
// Keys are UCI move sequences; values are the best follow-up UCI.
type OpeningBook map[string][]string // prefix-UCI -> candidate continuations
```

### 3.3 `BotColleague`

```go
package bot

// BotColleague is a standard match.Colleague, so Match never branches on isBot.
type BotColleague struct {
    userID   match.UserID // "bot:<legend_id>"
    color    match.Color
    mediator match.ChatMediator
    matchRef *match.Match      // set after Match construction
    engine   *engine.Searcher
    personality *Personality
    mu       sync.Mutex
    ctx      context.Context    // cancelled on resign/disconnect/timeout/shutdown
    cancel   context.CancelFunc
    thinking bool
    quipMu   sync.Mutex
    lastQuip time.Time
}

func (b *BotColleague) UserID() match.UserID { return b.userID }
func (b *BotColleague) Color() match.Color  { return b.color }
func (b *BotColleague) Deliver(ev protocol.ServerEvent) error { ... }
```

`Deliver(board_state_sync)` kicks off the search when it is the bot's turn (`matchRef.Front() == b.color`); `Deliver(chat_broadcast)` / `Deliver(game_over)` are recorded for quip triggers.

### 3.4 `bot/engine.Searcher`

```go
package engine

// Searcher runs a bounded Negamax search.
type Searcher struct {
    personality *bot.Personality
    book        bot.OpeningBook
    now         func() time.Time   // injected; never time.Now()
}

// BestMove returns a UCI string and the think time actually spent.
func (s *Searcher) BestMove(ctx context.Context, pos chess.Position, legal []chess.Move, ply int) (uci string, thinkMs int, err error)
```

Search budget: `DepthMin..DepthMax` plies, iterative deepening, quiescence until quiet, hard `ctx.Done()` cancellation at every node, transposition table sized by personality (≤ 4 MB), node counter with a soft time cap.

---

## 4. Personalities

| Legend | ID | Style tag | Opening book | Signature weights |
|---|---|---|---|---|
| Mikhail Tal | `tal` | "The Magician from Riga" | Sicilian, King's Indian | ↑ KingSafety, ↑ PieceActivity, sac-friendly material tolerance |
| Anatoly Karpov | `karpov` | "The Boa Constrictor" | Caro-Kann, Queen's Gambit | ↑ Prophylaxis, ↑ PawnStructure, ↓ opponent mobility |
| Bobby Fischer | `fischer` | "Classical Precision" | Ruy Lopez, Najdorf | ↑ BishopPair, ↑ OpenFiles, zero structural weakness tolerance |
| Magnus Carlsen | `carlsen` | "The Universal Grinder" | flexible, 1.d4/1.e4 | ↑ EndgameKing, ↑ PassedPawn, anti-draw, squeeze edges |
| Viswanathan Anand | `anand` | "The Lightning Kid" | 1.e4, Semi-Slav | fast ThinkMs, ↑ PieceCoordination, sharp tactics |
| Paul Morphy | `morphy` | "The Pride of New Orleans" | Evans Gambit, Italian, King's Gambit | ↑ development tempo, central control, gambit-friendly |

### ELO-adaptive strength

`DepthMin/DepthMax` and `NoiseCP` are scaled by the human rating:

| Human rating | Depth | ThinkMs | NoiseCP |
|---|---|---|---|
| < 1200 | 2–3 | 200 | 60 |
| 1200–1599 | 3–4 | 400 | 40 |
| 1600–1999 | 3–4 | 600 | 20 |
| ≥ 2000 | 4–5 | 800 | 0 |

Move selection: score all legal moves, add `uniform(0, NoiseCP)` centipawn noise, softmax over top-N, pick the argmax. Noise = 0 for ≥ 2000 (deterministic).

---

## 5. Concurrency, Resource Safety & Shutdown

| Guard | Mechanism |
|---|------|
| Search cancellation | `context.WithCancel` per bot match; cancelled on resign, disconnect, move timeout, or `GameManager.Shutdown(ctx)`. `Shutdown` waits on a `sync.WaitGroup` of active bot searches before returning. |
| Concurrent search cap | Worker semaphore (buffered channel) of size `TERMCHESS_BOT_MAX_CONCURRENT` (default `4` on 1 vCPU). Excess searches block, not spawn unbounded goroutines. |
| Think-time cap | Hard deadline `now()+ThinkMs` via `context.WithTimeout`; engine returns best-so-far on deadline. |
| Memory cap | Transposition table ≤ 4 MB per personality; shared read-only. |

---

## 6. Protocol Extensions (additive, v1 compatible)

All additions are **optional fields** — existing `v: 1` envelopes round-trip unchanged.

### 6.1 Client → Server

```
create_bot_match { legend_id, time_control {initial_ms, increment_ms}, color_pref, rated? }
```

`queue_join` gains optional `allow_bot_fallback: bool` (default `true`).

### 6.2 Server → Client

`match_found` payload gains optional fields:
```
opponent { user_id, username, rating, games_played, is_bot?, legend_id?, style_tag? }
```

`auth_ok` gains optional:
```
legend_roster [{ id, name, tag, style_tag, openings[] }]   // or a separate list_legends request
```

`board_state_sync` unchanged; the thinking indicator is client-side (`[BOT · Tal] is thinking…`).

---

## 7. TUI Updates (Rust client, additive)

- **Lobby:** new `Play vs Legend` row. `j/k` select a Champion; `h/l` pick colour/difficulty (ELO band); `Enter` sends `create_bot_match` and enters `Screen::Match` directly.
- **Match header:** `[BOT · Tal]` badge when `opponent.is_bot`; `Tal is thinking…` indicator while `BotColleague.thinking == true`.
- **Status line:** updated hints (bot badge shown in Match hints).
- **Tests:** snapshot tests for `Play vs Legend` selector, `[BOT]` badge, thinking indicator; update tests for `create_bot_match` dispatch and focus/mode transitions with a bot opponent.

---

## 8. Test Plan

| Layer | Test | What it verifies |
|---|---|---|
| `bot/engine` | `BenchmarkNegamax`, `BenchmarkQuiescence` | < 1 ms/op on start position, 0 allocs after warm-up |
| `bot/engine` | `TestContextCancellation` | search stops within deadline on `ctx.Done()` |
| `bot` | `TestStyleDifferentiation` | identical tactical vs positional FENs → Tal and Karpov rank candidate moves differently |
| `bot` | `TestBotColleagueIsColleague` | `BotColleague` satisfies `match.Colleague` (compile-time assertion) |
| `match` | `TestHumanVsBotFullGame` | full game over WS; bot moves within budget; game ends cleanly |
| `manager` | `TestEmptyQueueBotFallback` | queue timeout → `match_found{is_bot:true}`; bot matched to rating |
| `manager` | `TestShutdownCancelsBotSearch` | `Shutdown(ctx)` cancels in-flight search, `goleak` clean, `-race` clean |
| `e2e` | `TestBotFallbackAndLegendGame` | empty-queue fallback + full human-vs-Legend game + resign cancellation |
| TUI | `snapshot_bot_legend_selector`, `snapshot_bot_badge_thinking` | render at 100×30 / 60×20 |

---

## 9. Configuration

| Env / flag | Default | Meaning |
|---|---|---|
| `TERMCHESS_BOT_FALLBACK_MS` | `12000` | ms in Quick Match queue before bot fallback |
| `TERMCHESS_BOT_MAX_CONCURRENT` | `4` | concurrent bot search worker cap |
| `allow_bot_fallback` (queue_join) | `true` | opt out of auto-fallback |
| `TERMCHESS_ALLOW_RATED_BOTS` | `false` | operator flag to permit rated bot matches |

---

## 10. Risks

| Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|
| Bot search starves human matches on 1 vCPU | Medium | High | Worker semaphore cap; bounded ThinkMs; `-race`/load e2e |
| Goroutine leak on disconnect mid-search | Low | High | `context.WithCancel` + `WaitGroup` in `Shutdown`; `goleak` gate |
| Personality differences too subtle | Medium | Medium | Style-differentiation unit tests on tactical vs positional FENs |
| Rated Elo farming vs bots | Medium | High | Bot matches unrated by default; `is_bot` tagged in DB; operator opt-in |
| `Match` gains `isBot` branches | Low | High | Compile-time interface assertion; code review rule |

---

## 11. Traceability

| Brief requirement | Ticket(s) |
|---|---|
| BotColleague Colleague adapter, no `isBot` in Match | 23 |
| Personality + Evaluator strategy pattern | 21, 22 |
| ELO-adaptive strength | 22 |
| Empty-queue fallback + direct `Play vs Legend` | 23 |
| Protocol additive extensions | 24 |
| TUI Legend selector, `[BOT]` badge, thinking indicator | 24 |
| Concurrency guardrails, `goleak`, `-race` | 23, 25 |
| E2E human-vs-Legend games | 25 |

---

_End of `plans/06-legend-bots-and-ai.md`. The implementation tickets are in `plans/04-tickets-and-milestones.md` §Milestone 7._
