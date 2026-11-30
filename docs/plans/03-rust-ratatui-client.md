# 03 — Rust Client: `ratatui` TUI, TEA Loop, and Async WebSocket

> Status: **Approved design baseline** · Crate: `client/` (`termchess`) · Tickets: `TICKET-11` … `TICKET-14`
>
> The client is a **renderer plus an input compiler**. It never decides the outcome of a game,
> never owns the clock, and never trusts its own move legality beyond optimistic highlighting.
> Everything it displays comes from the last authoritative `board_state_sync`.

---

## 1. Crate Layout & Dependencies

```
client/
├── Cargo.toml            # [package] termchess, edition 2021, rust-version 1.82
├── build.rs              # bakes DEFAULT_SERVER_URL (see §8.0)
├── src/
│   ├── main.rs           # clap CLI, terminal init, run App
│   ├── app.rs            # TEA runtime: event loop, select!, tick budget
│   ├── model.rs          # Model + Screen + Focus + overlays (pure data)
│   ├── message.rs        # Message enum (UI intent | net event | tick)
│   ├── update.rs         # pure fn update(&mut Model, Message) -> Vec<Command>
│   ├── view.rs           # top-level layout dispatch
│   ├── command.rs        # Command enum (effects requested by update)
│   ├── config.rs         # --server / TERMCHESS_SERVER / baked default precedence
│   ├── protocol/mod.rs   # serde mirrors of protocol/v1 (Envelope, ClientMessage, ServerEvent)
│   ├── net/ws.rs         # tokio task: connect, handshake, read/write, reconnect
│   ├── chess/mod.rs      # local board mirror + SAN/UCI helpers (display only)
│   ├── chess/board.rs
│   └── ui/
│       ├── lobby.rs      # stats, quick match, friend room, server counter
│       ├── board.rs      # 8x8 renderer, cursor, highlights
│       ├── chat.rs       # chat pane + composer
│       ├── history.rs    # SAN move list + clocks
│       ├── status.rs     # status/error/toast bar
│       ├── help.rs       # keybinding overlay
│       ├── theme.rs      # palette, glyph sets (unicode/ascii)
│       └── widgets.rs    # shared: gauge, badge, key hints
└── tests/
    ├── update_test.rs
    ├── input_test.rs
    └── snapshot_test.rs
```

```toml
[dependencies]
ratatui = "0.29"
crossterm = { version = "0.28", features = ["event-stream"] }
tokio = { version = "1", features = ["rt-multi-thread", "macros", "net", "time", "sync", "signal"] }
tokio-tungstenite = "0.24"
futures-util = "0.3"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
clap = { version = "4", features = ["derive"] }
anyhow = "1"
thiserror = "2"
tracing = "0.1"
tracing-subscriber = "0.3"
unicode-width = "0.2"
```

No `reqwest`, no `async-trait`, no `tui-*` mega-crates. Dependency additions require a note in the
PR body explaining why std/ratatui cannot do the job.

---

## 2. Runtime Architecture

### 2.1 Threads and tasks

```
┌──────────────────────────── main thread ────────────────────────────┐
│  ratatui Terminal<CrosstermBackend<Stdout>>                          │
│  loop {                                                              │
│     drain rx.try_recv()  → update(model, msg)                        │
│     drain cmd_rx         → send ClientMessage on ws_tx (non-blocking) │
│     terminal.draw(|f| view(&model, f))                               │
│     if event::poll(16ms) { let ev = event::read(); → Message::Key }  │
│  }                                                                   │
└──────────────────────────────────────────────────────────────────────┘
          ▲ mpsc::Unbounded<Message::Net>        │ mpsc::Unbounded<ClientMessage>
          │                                      ▼
┌──────────────────────── tokio runtime ──────────────────────────────┐
│  ws_task: connect → handshake → split → read_loop + write_loop       │
│           reconnect with jittered exponential backoff (0.5s…15s)     │
│  ticker:  250ms → Message::Tick (clock redraw, ping watchdog)        │
└──────────────────────────────────────────────────────────────────────┘
```

**Hard rule:** the UI thread never blocks on IO and never `.await`s. The network task never mutates
`Model`. Cross-boundary communication is exclusively:

- `ui → net`: `mpsc::UnboundedSender<ClientMessage>` (`NetCmd`)
- `net → ui`: `mpsc::UnboundedSender<Message>` (wrapped as `Message::Net(ServerEvent)` or
  `Message::NetDown { reason }`)

Why unbounded? Messages are tiny and bounded by the server's rate limits; unbounded channels remove
a class of "UI freezes because the socket is backpressured" bugs. The drain loop caps work per
frame (max 256 messages) so a burst cannot starve rendering.

### 2.2 Frame budget

| Work | Budget |
|---|---|
| Drain inbound messages | ≤ 256 msgs / frame |
| Draw | ≤ 12 ms typical (16 ms target frame) |
| Input poll | 16 ms timeout (60 FPS) |
| Tick | 250 ms (clock display, spinner) |

If draw exceeds 16 ms sustained (measured with `tracing` span), the board renderer must switch to
diffing cached widgets. `TICKET-12` includes a 100×100 board redraw benchmark.

---

## 3. The Elm Architecture (TEA)

### 3.1 Types

```rust
// model.rs
pub struct Model {
    pub screen: Screen,
    pub conn: ConnState,
    pub me: Option<User>,
    pub server_stats: Option<ServerStats>,

    // Lobby
    pub lobby: LobbyState,          // tab, room_code_input, join_code_input
    pub queue: QueueState,          // queued, elapsed, tolerance, position

    // Match
    pub game: Option<GameView>,     // authoritative snapshot + derived UI state
    pub chat: ChatState,            // messages, input buffer, scroll, unread
    pub focus: Focus,               // Board | Chat
    pub mode: InputMode,            // Normal | Command | ChatCompose
    pub command_buf: String,
    pub cursor: Square,
    pub pending_move: Option<PendingMove>,
    pub flash: Option<Flash>,       // transient error highlight {square, until}
    pub toasts: VecDeque<Toast>,

    // UI
    pub show_help: bool,
    pub should_quit: bool,
    pub tick: u64,
    pub theme: Theme,
}

pub enum Screen { Connect, Lobby, Match, GameOver }
pub enum Focus { Board, Chat }
pub enum InputMode { Normal, Command, ChatCompose }

pub struct GameView {
    pub snapshot: BoardStateSync,   // last authoritative
    pub board: LocalBoard,          // parsed FEN; render + SAN lookup only
    pub my_color: Color,
    pub cursor: Square,
    pub selected: Option<Square>,
    pub legal_targets: HashSet<Square>,   // from snapshot.legal_moves for `selected`
    pub move_log: Vec<HistoryEntry>,
    pub clocks: Clocks,
    pub result: Option<GameOver>,
}
```

```rust
// message.rs
pub enum Message {
    Tick,
    Key(KeyEvent),
    Resize(u16, u16),
    Net(ServerEvent),
    NetConnected,
    NetDown { reason: String },
    NetError(String),
    Quit,
}
```

```rust
// command.rs  — effects, applied by app.rs
pub enum Command {
    Send(ClientMessage),
    Disconnect,
    ReconnectNow,
    PersistToken(String),
    Flash(u16, u16),               // status bar message, duration handled by update
}
```

### 3.2 Reducer

```rust
pub fn update(model: &mut Model, msg: Message) -> Vec<Command>
```

Properties (tested in `tests/update_test.rs`):

- **Pure** except for `model` mutation — no IO, no time reads (`Tick` carries no timestamp;
  `model.tick` increments).
- **Total** — every `(Screen, Message)` pair has a defined outcome; unknown server events are
  ignored with a debug log at the network boundary, never panic.
- **Deterministic** — the same message sequence yields an identical model (asserted by cloning and
  replaying in tests).
- **No panics on malformed input** — all parsing returns `Result` and is folded into `Command::Flash`
  or an inline form error.

Dispatch sketch:

```rust
match msg {
    Message::Key(k) => handle_key(model, k),
    Message::Tick => { model.tick += 1; handle_local_clock(model) }
    Message::Net(ev) => handle_net(model, ev),
    Message::NetDown { reason } => {
        model.conn = ConnState::Reconnecting { attempt: 0 };
        model.toasts.push(Toast::warn(format!("disconnected: {reason}")));
        vec![]
    }
    ...
}
```

`handle_net` is the only place that applies authoritative state:

```rust
ServerEvent::BoardStateSync(s) => {
    model.apply_sync(s);          // rebuild LocalBoard, legal targets, clocks, screen = Match
    model.pending_move = None;    // confirm or discard optimistic move
    vec![]
}
```

### 3.3 Optimistic local moves (latency masking only)

On `Enter` over a legal target:

1. `model.pending_move = Some(PendingMove { from, to, sent_at: tick })`.
2. Render the piece at the destination immediately, with a faint "pending" tint.
3. Send `make_move`.
4. On `board_state_sync` with the matching ply → clear pending (authority confirmed).
5. On `error{code:"illegal_move"|"not_your_turn"}` → clear pending, restore the previous board,
   flash the destination red, toast the message.
6. If no reply within 5 s (Tick counter) → show "awaiting server…" and disable input until sync.

The pending overlay is **never** persisted into `LocalBoard`; it is a render-time transform. This
guarantees a desynced optimistic move cannot poison the model.

---

## 4. Screen Specifications

### 4.1 Connect

```
┌ chess ────────────────────────────────────────────────────────┐
│                                                               │
│        ♜ ♞ ♝ ♛ ♚ ♝ ♞ ♜        terminal chess                  │
│        ♟ ♟ ♟ ♟ ♟ ♟ ♟ ♟        for developers                 │
│        · · · · · · · ·                                        │
│        · · · · · · · ·        server  ws://127.0.0.1:8080/ws  │
│        · · · · · · · ·                                        │
│        ♙ ♙ ♙ ♙ ♙ ♙ ♙ ♙        username [ sachin_________ ]   │
│        ♖ ♘ ♗ ♕ ♔ ♗ ♘ ♖        password [ •••••••_________ ]   │
│                                                               │
│        [ Enter ] connect          [ ? ] help    v0.1.0        │
└───────────────────────────────────────────────────────────────┘
```

- Fields are focusable with `Tab`/`Shift-Tab`; `Enter` submits; errors render under the field.
- Server URL from `--server` / `TERMCHESS_SERVER`; username from `--username` / `TERMCHESS_USERNAME`.
- Token auto-login: if `~/.config/chess/session.json` holds an unexpired token, skip the form and
  connect immediately (a `--no-token` flag forces re-auth).

### 4.2 Lobby

```
┌ sachin  ♙ 1420  ·  19W 16L 2D  ● online ─────────── 12 matches live ┐
│                                                                     │
│  ┌ Quick match ─────────────────┐  ┌ Play with a friend ──────────┐ │
│  │  Time control:  10+0 ▸       │  │  [ c ] create room           │ │
│  │  Rated:         yes          │  │                              │ │
│  │  [ Enter ] find opponent     │  │  code  [ K7Q2M9____ ]        │ │
│  │                              │  │  [ j ] join                  │ │
│  │  queued · 0:06 · ±150        │  │                              │ │
│  └──────────────────────────────┘  └──────────────────────────────┘ │
│                                                                     │
│  Recent:  vs magnus_fan 1-0  ·  vs anna_k ½-½  ·  vs devnull 0-1     │
│                                                                     │
│  ? help   q quit                                                     │
└─────────────────────────────────────────────────────────────────────┘
```

Widgets: `Paragraph` (header), two `Block`s with `Layout::horizontal([Percentage(50), Percentage(50)])`,
`Gauge`/`Line` for the queue timer, `Table` for recent games (loaded lazily from `auth_ok` +
optional `history` request in v1.1). Server match counter updates from `server_notice`/`auth_ok`
and a 30 s `ping` reply.

States rendered distinctly: idle, queued (spinner + elapsed + tolerance), matching (brief
"opponent found" flash), error (inline red line, auto-clears after 4 s).

### 4.3 Match

```
┌ magnus_fan 1495 ──────────────────────────────── 09:57  ● live ────┐
│ ┌ Board ─────────────────────────┐ ┌ Moves ──────────────────────┐ │
│ │   a  b  c  d  e  f  g  h       │ │ 1. e4      e5               │ │
│ │ 8 ♜ ♞ ♝ ♛ ♚ ♝ ♞ ♜  8          │ │ 2. Bc4     Nc6              │ │
│ │ 7 ♟ ♟ ♟ ♟ ♟ ♟ ♟ ♟  7          │ │ 3. Qh5     Nf6??            │ │
│ │ 6 · · · · · · · ·  6          │ │ 4. Qxf7#                    │ │
│ │ 5 · · · · · · · ·  5          │ │                             │ │
│ │ 4 · · · · ♙ · · ·  4          │ │ ── clocks ──                │ │
│ │ 3 · · · · · · · ·  3          │ │ white 09:57  black 09:41    │ │
│ │ 2 ♙ ♙ ♙ ♙ · ♙ ♙ ♙  2          │ │                             │ │
│ │ 1 ♖ ♘ ♗ ♕ ♔ ♗ ♘ ♖  1          │ │ ── captured ──              │ │
│ │   a  b  c  d  e  f  g  h       │ │ white: ♟        black: ♙    │ │
│ └────────────────────────────────┘ └─────────────────────────────┘ │
│ ┌ Chat ───────────────────────────────────────────────────────────┐ │
│ │ 10:04 magnus_fan  gl hf                                         │ │
│ │ 10:04 sachin      gl!                                           │ │
│ │ > _                                                             │ │
│ └─────────────────────────────────────────────────────────────────┘ │
│ NORMAL  hjkl move cursor · Enter select · e2e4 type · Tab chat · : cmd│
└─────────────────────────────────────────────────────────────────────┘
```

Layout (80×24 minimum, degrades gracefully at 60×20):

```rust
let rows = Layout::vertical([
    Constraint::Length(1),      // header: opponent, clock, status
    Constraint::Min(10),        // board + side panel
    Constraint::Length(6),      // chat
    Constraint::Length(1),      // key hints / mode indicator
]);
let cols = Layout::horizontal([Constraint::Percentage(58), Constraint::Percentage(42)]);
```

Board cell = 2 terminal columns × 1 row: `"♙ "` with background color. Rank/file labels are rendered
in the surrounding `Block` border padding, not inside cells.

### 4.4 Game over overlay

Centered `Clear` + `Paragraph` over the board:

```
        ╔══════════════════════════════════╗
        ║           Checkmate              ║
        ║      white wins · Qxf7#          ║
        ║      rating 1420 → 1432 (+12)    ║
        ║                                  ║
        ║   [ r ] rematch   [ l ] lobby    ║
        ╚══════════════════════════════════╝
```

---

## 5. Board Renderer

### 5.1 Cell model

```rust
struct CellStyle {
    glyph: char,          // piece or '·' for empty light/dark fill
    fg: Color,
    bg: Color,
    modifier: Modifier,   // BOLD for last move, REVERSED for cursor, etc.
}
```

Priority when composing a cell (last wins):

1. base square color (light `#b58863`-ish / dark `#3b2a20`-ish, theme-swappable)
2. piece glyph + side color (White `#f0d9b5`, Black `#1e1e1e` in truecolor; ANSI fallback)
3. last-move highlight (bg tint)
4. legal-target dot (`•` at 40% or a corner glyph for empty squares, ring for captures)
5. check square (red bg, blinking off in `--no-blink` mode)
6. cursor (reverse video)
7. pending move (dim + italic modifier)
8. flash error (bright red bg for ~600 ms)

### 5.2 Glyph sets

| Mode | White | Black | Empty light | Empty dark |
|---|---|---|---|---|
| `unicode` (default) | `♔♕♖♗♘♙` | `♚♛♜♝♞♟` | `·` | `·` |
| `ascii` (`--ascii` or `NO_UNICODE=1`) | `KQRBNP` | `kqrbnp` | `.` | `.` |

Auto-detect: if `LANG` lacks `UTF-8` or `TERM` is `linux`, default to ASCII. The board is width-2 per
cell; the renderer measures with `unicode_width` to avoid misalignment with CJK/emoji in chat.

### 5.3 Orientation

The board flips for Black (`my_color == Black` ⇒ rank 8 at the bottom). `f` toggles manual flip.
Cursor coordinates are stored in **board space** (a1..h8) and mapped at render time, so flipping
never desyncs input.

---

## 6. Input Model

Three modes, one state machine. Mode is displayed in the bottom bar.

### 6.1 Normal mode

| Key | Action |
|---|---|
| `h` `j` `k` `l` / arrows | Move cursor one square (bounds-checked) |
| `H` `J` `K` `L` | Jump 4 squares |
| `Enter` / `Space` | Select piece → highlight legal targets; second press on target sends move |
| `Esc` | Clear selection / cancel pending |
| `u` | Undo selection only (never server state) |
| `Tab` | Focus chat composer |
| `i` | Start algebraic input at cursor |
| `:` | Enter command mode |
| `f` | Flip board |
| `?` | Help overlay |
| `q` | Leave match → confirm overlay (`y` resign / `n` cancel) |

### 6.2 Algebraic input

Press `i` (or just start typing a letter when the board is focused and no selection is active):

```
input buffer: "e2e4"          → UCI fast path
input buffer: "O-O"           → castling (kingside)
input buffer: "O-O-O"         → queenside
input buffer: "e8q"           → promotion shorthand (from-cursor pawn)
input buffer: "Nf3" / "exd5"  → SAN, resolved locally against legal_moves
```

Parser rules (`tests/input_test.rs`):

- Normalize: lowercase files/ranks, uppercase piece letters and `O`.
- Accept `e2-e4`, `e2 e4`, `e2e4` (separators stripped).
- Accept `0-0` as `O-O` (common typo), reject `o-o`.
- SAN resolution: build the candidate list from `snapshot.legal_moves` + `LocalBoard`, then match
  by SAN string (case-sensitive piece letter, tolerant of `Qxf7` vs `Qxf7#` — the `+`/`#` suffix is
  optional on input).
- Ambiguity (`Nf3` when two knights can reach f3) → render the candidates in the status bar and
  require disambiguation (show `Ngf3` / `Nef3` hints).
- Invalid input → flash the status bar, keep the buffer so the user can correct it.
- `Enter` commits, `Esc` cancels, `Backspace` edits.

### 6.3 Command mode (`:`)

```
:resign        → confirm overlay → send `resign`
:quit          → leave to lobby (resigns if a game is active, with confirmation)
:draw          → send `request_draw`
:flip          → toggle orientation
:ascii         → toggle glyph set
:help          → overlay
:reconnect     → force WS reconnect
:debug         → toggle protocol trace pane (dev builds)
```

Command palette: as the user types `:` a filtered list of commands renders above the status bar
(fuzzy prefix match). Unknown command → inline `E492: Not a command: foo` style message.

### 6.4 Chat compose

`Tab` from board → composer (caret blinks, cursor keys edit, `Enter` sends, `Esc`/`Tab` return to
board). While composing, `hjkl` type letters, **not** moves — this is the most common source of
confusion, so the mode indicator turns amber and the board cursor dims.

Chat constraints mirror the server: 500 chars, newline → send. A failed send (rate limited, match
over) restores the text into the composer with an error line.

---

## 7. Chat Pane

```rust
pub struct ChatState {
    pub messages: VecDeque<ChatLine>,   // cap 200, drop oldest
    pub input: String,
    pub scroll: usize,                  // 0 = pinned to bottom
    pub unread: usize,
    pub error: Option<String>,
}
```

- System messages styled dim/italic with a leading `·`.
- Own messages right-aligned? No — terminal parity is better: prefix with username, color-coded
  per participant (stable hash → 1 of 6 palette colors).
- Timestamps `HH:MM` from the server's `at` field, converted to local time; if parsing fails, omit.
- `PageUp/PageDown` scroll the pane when chat is focused; new messages only auto-scroll when
  `scroll == 0` (i.e. user has not scrolled up); unread badge otherwise.
- `/me` is not supported server-side in v1; plain text only.

---

## 8. Network Task (`net/ws.rs`)

### 8.0 Server URL resolution (compile-time default + runtime override)

The distributed binary must work with **zero configuration** against the hosted server, while
remaining fully usable against a self-hosted one.

```rust
// build.rs
fn main() {
    let url = std::env::var("TERMCHESS_DEFAULT_SERVER_URL")
        .unwrap_or_else(|_| "wss://termchess.fly.dev/ws".to_string());
    println!("cargo:rustc-env=DEFAULT_SERVER_URL={url}");
    println!("cargo:rerun-if-env-changed=TERMCHESS_DEFAULT_SERVER_URL");
}
```

```rust
// config.rs
pub const BAKED_SERVER_URL: &str = env!("DEFAULT_SERVER_URL");

pub fn resolve_server(cli: Option<String>) -> String {
    cli
        .or_else(|| std::env::var("TERMCHESS_SERVER").ok())
        .unwrap_or_else(|| BAKED_SERVER_URL.to_string())
}

pub fn validate(url: &str) -> Result<Url> { /* scheme must be ws|wss, must have host */ }
```

Precedence: `--server` → `TERMCHESS_SERVER` → `DEFAULT_SERVER_URL` (build-time) → built-in
`ws://127.0.0.1:8080/ws` fallback if the bake is empty. Every connection screen and the
`--version` output show the resolved URL and its source (`flag|env|default|baked`), so users can
diagnose "why is it connecting there?" in one glance.

Release builds bake a production `wss://` URL; local `cargo build` bakes the localhost default.
CI asserts that a `TERMCHESS_DEFAULT_SERVER_URL` build produces a binary whose `--show-config`
reports the injected value.

```rust
pub struct NetHandle {
    pub tx: mpsc::UnboundedSender<ClientMessage>,
    pub shutdown: Arc<AtomicBool>,
}

pub fn spawn(server_url: String, token: Option<String>, ui_tx: mpsc::UnboundedSender<Message>) -> NetHandle
```

Behavior:

1. Parse URL; reject non-`ws(s)://` schemes with `Message::NetError`.
2. Connect with a 10 s timeout. On failure → `NetDown`, backoff `min(500ms * 2^attempt, 15s)` plus
   ±20% jitter, retry indefinitely while `!shutdown`.
3. Send `auth` immediately (token if present, else username/password captured at connect screen).
4. Split into read/write halves with `futures_util::StreamExt::split`.
5. Read loop: decode `Envelope`; on `type == "auth_ok"` → `Message::Net(..)`. Unknown types are logged
   at `debug` and dropped. Invalid JSON closes the connection with a toast (protocol violation).
6. Write loop: serialize + send; if the socket is closed, surface `NetDown` once (dedupe with a flag).
7. Client ping every 15 s (`{"type":"ping"}`) to keep NAT mappings alive; server pong resets the
   watchdog.
8. Reconnect → after `auth_ok`, if `model.last_match_id` is set and status was `Match`, send
   `resume_match`; on `match_not_found`, return to lobby with a toast.

**Token persistence:** on first `auth_ok`, if `--save-token` (default on) and the config dir is
writable, write `{token, user_id, username}` with mode `0600`. Never log the token; redact in
`Debug` impls.

**Backpressure:** if `ui_tx` is closed (UI exited), the task exits. If `tx` send fails (UI exited),
same. No detached tasks survive the app.

---

## 9. Error, Status, and Toasts

| Severity | Rendering | Duration |
|---|---|---|
| Info | status bar, dim | 2 s |
| Warn | status bar amber + toast top-right | 4 s |
| Error | status bar red + toast | 6 s or until dismissed |
| Fatal (proto mismatch, banned) | modal overlay | requires key |

Toast queue is capped at 3; older ones are dropped. Errors never replace the board.

Connection banner: when `ConnState != Connected`, a 1-line strip replaces the key hints:
`⚠ reconnecting (attempt 3, retry in 4s) · [r] retry now`.

---

## 10. Clock Rendering (cosmetic only)

The server sends `clocks: {white_ms, black_ms, active, server_time_ms}`. The client anchors a local
monotonic offset at receipt and decrements the active side on `Tick`. Drift is corrected on every
`board_state_sync` (which arrives at least once per move). Display is `MM:SS`, turning `MM:SS.d`
under 20 s and red under 10 s. When `active` is `null` (paused/match over), the display freezes.

This is deliberately cosmetic: if the client clock hits 0, it shows `00:00` and waits for the
authoritative `game_over`.

---

## 11. Testing Strategy

### 11.1 Unit (no terminal)

- `update_test.rs`: table-driven `(initial Model, Message) → (Model assertions, Commands)`.
  Covers screen transitions, selection, pending-move lifecycle, sync application, game over,
  reconnect banner.
- `input_test.rs`: algebraic parser — 60+ cases including promotions, castling, ambiguity,
  invalid squares, SAN suffix tolerance, and Unicode piece letters pasted from the clipboard.
- `core::tests`: board flip coordinate mapping (render→board round trip for all 64 squares);
  SAN disambiguation helper.

### 11.2 Snapshot (TestBackend)

```rust
let mut term = Terminal::new(TestBackend::new(100, 30)).unwrap();
term.draw(|f| view(&model, f)).unwrap();
assert_eq!(term.backend().buffer(), &expected);
```

Golden snapshots: lobby idle, lobby queued, match initial, match with check, match with chat,
game-over overlay, help overlay, 60×20 degraded layout. Stored in `tests/snapshots/*.txt`.
Regeneration requires `UPDATE_SNAPSHOTS=1` and a human review in the PR diff.

### 11.3 Integration (headless client against a fake server)

`tests/net_test.rs` spins a `tokio-tungstenite` echo server, drives `ws_task` through:
auth → match_found → sync → move → error → reconnect. Asserts the channel message sequence.

### 11.4 Manual QA script (documented in `TICKET-14` acceptance)

Run server + two tmux panes; verify: queue pairing, board orientation for Black, algebraic `e2e4`,
castling `O-O`, promotion `e7e8q`, chat isolation, resign, disconnect/reconnect, 60×20 resize.

---

## 12. Accessibility & Terminal Compatibility

- Respects `NO_COLOR` (falls back to bold/reverse only) and `--theme mono`.
- `--ascii` for terminals without Nerd/Unicode glyph coverage; never requires a Nerd Font, but
  renders nicer with one (documented as optional).
- Detects terminal size on every `Resize`; has a minimum size guard (60×20) that renders a
  "terminal too small" message rather than panicking.
- `Ctrl-C` always exits cleanly (restores the terminal via a `Drop` guard, including on panic).
- Panic hook restores raw mode before printing the backtrace.

---

## 13. Traceability

| Requirement | Where |
|---|---|
| TEA `Model` / `Message` / `update` / `view` | §3 |
| `tokio` WS background task via `mpsc` | §2.1, §8 |
| Lobby screen with stats, quick match, friend code, live counter | §4.2 |
| Match screen: board, Vim + algebraic input, legal highlights, check banner, history, chat | §4.3, §5, §6, §7 |
| `:quit` / `:resign` | §6.3 |
| Chat focus via `Tab` / `:` | §6.3, §6.4 |
