# 01 — Go Domain Core: Board, Pieces, and Chess Rules

> Status: **Approved design baseline** · Package: `server/internal/chess` · Tickets: `TICKET-04` … `TICKET-06`
>
> Translation note: the C++ reference used classes, `std::map<Position, Piece*>`, and virtual
> dispatch for rules. In Go we use value types, explicit interfaces, and a board that owns its
> pieces by value but exposes stable pointers only through a read-only snapshot API.
> The **patterns and invariants are preserved**; the mechanics are idiomatic Go.

---

## 1. Package Contract

`internal/chess` is a pure, deterministic library:

```go
// No imports of net, database/sql, os, log, or time.Now().
// The only clock/time dependency is passed in as parameters (clocks live in internal/match).
```

Public surface (frozen at TICKET-06):

```go
type Color uint8      // White | Black
type PieceType uint8  // King Queen Rook Bishop Knight Pawn
type Square uint8     // 0..63, a1=0, h1=7, a8=56, h8=63

type Position struct { File, Rank uint8 }   // 0-based file/rank, a1 = {0,0}
func ParseSquare(s string) (Square, error)  // "e4"
func (s Square) String() string             // "e4"
func (s Square) File() uint8; func (s Square) Rank() uint8

type Piece struct {
    Type     PieceType
    Color    Color
    HasMoved bool      // castling rights + first-move semantics
    ID       uint16    // stable identity for the piecePositions map / UI tray
}

type Move struct {
    From, To   Square
    Promotion  PieceType // None unless a pawn promotes
    Flag       MoveFlag  // Quiet | Capture | DoublePush | EnPassant | CastleK | CastleQ | Promotion
}

type Game struct { /* unexported */ }

func NewGame() *Game
func (g *Game) Snapshot() Snapshot              // immutable, serializable
func (g *Game) LegalMoves() []Move              // for the side to move
func (g *Game) Apply(m Move) (MoveResult, error)
func (g *Game) Status() Status                  // InProgress | Check | Checkmate | Stalemate | Draw*
func (g *Game) Turn() Color
```

`ChessRules` strategy interface (so variants can be installed later):

```go
type Rules interface {
    Name() string
    LegalMoves(g *Game) []Move
    IsLegal(g *Game, m Move) bool
    Apply(g *Game, m Move) (MoveResult, error)   // mutates g, returns SAN + status
    Status(g *Game) Status
}
```

`StandardRules` is the only implementation in v1 and is the default wired by `match.NewMatch`.
The interface exists to satisfy the Strategy pattern from the reference without over-engineering:
`Game` delegates to its `Rules`, never the reverse.

---

## 2. Coordinate System & Position

Board array index: `sq = rank*8 + file` with `a1 = 0`.

```
   file: 0  1  2  3  4  5  6  7
 rank 7:  a8 b8 c8 d8 e8 f8 g8 h8   (56..63)
 rank 6:  a7 …                     (48..55)
 …
 rank 0:  a1 b1 c1 d1 e1 f1 g1 h1   (0..7)
```

`Square` is a `uint8` (0–63) rather than a struct — this keeps the fen parser, the position map,
and move lists compact, and makes invalid squares impossible to represent by construction.

`Position{File, Rank}` is retained for **API ergonomics** (line/ray math, UI coordinates) and is
converted with `SquareOf(Position)`. The rules engine internally uses `Square`.

Helpers required:

```go
func (s Square) File() uint8 { return uint8(s) & 7 }
func (s Square) Rank() uint8 { return uint8(s) >> 3 }
func (s Square) IsLight() bool { return (s.File()+s.Rank())%2 == 1 }
func Offset(s Square, df, dr int) (Square, bool)  // bounds-checked
func Ray(s Square, df, dr int) []Square           // stops at board edge, inclusive of s? (exclusive)
```

**Sanity invariants tested in `position_test.go`:**
`ParseSquare("a1")==0`, `ParseSquare("h8")==63`, round-trip for all 64 squares,
`ParseSquare("i1")`, `""`, `"a0"`, `"a9"`, `"e44"` all error with `ErrBadSquare`.

---

## 3. Piece Model & `PieceFactory`

```go
type PieceType uint8
const (
    None PieceType = iota
    King; Queen; Rook; Bishop; Knight; Pawn
)

type Color uint8
const (
    White Color = iota
    Black
)

func (c Color) Opposite() Color
func (c Color) String() string  // "white" / "black"  (matches wire protocol)
func (t PieceType) FENChar(c Color) byte
```

### 3.1 Factory

The reference `PieceFactory` created polymorphic pieces. In Go, pieces are **values**, so the
factory becomes a validated constructor + descriptor registry:

```go
// piece_factory.go
type PieceSpec struct {
    Type      PieceType
    Value     int      // material for eval/insufficient-material checks
    Glyph     rune     // ♔♕♖♗♘♙ (white) / ♚♛♜♝♞♟ (black) chosen by UI
    StartRank uint8    // back-rank origin, for captured-tray ordering
}

var specs = map[PieceType]PieceSpec{
    King:   {King, 0, 'K', 4},
    Queen:  {Queen, 9, 'Q', 3},
    Rook:   {Rook, 5, 'R', 0},
    Bishop: {Bishop, 3, 'B', 2},
    Knight: {Knight, 3, 'N', 1},
    Pawn:   {Pawn, 1, 'P', 0},
}

func NewPiece(t PieceType, c Color) (Piece, error)  // errors on None / unknown type
func MustPiece(t PieceType, c Color) Piece
func Spec(t PieceType) PieceSpec
func (p Piece) IsZero() bool
func (p Piece) FEN() byte
func (p Piece) String() string  // "wQ", "bP"
```

Factory validation guarantees: `NewPiece(None, _)` → `ErrUnknownPieceType`; `NewPiece(Pawn, White)`
has `HasMoved == false`; pieces returned by value can be stored in the array and re-created from
FEN deterministically (FEN import sets `HasMoved = false` except where castling rights say so —
castling rights are stored on the *board*, not derived from `HasMoved` on import; see §5.4).

**Design decision:** `HasMoved` is maintained per piece (faithful to the reference and useful for
UI "has moved" hints), but **legality of castling reads explicit board rights**
(`WK, WQ, BK, BQ`) because FEN cannot express per-piece history. This avoids the classic bug
where a rook returns to a1 and castling becomes wrongly legal.

---

## 4. Board

```go
type Board struct {
    // Authoritative cell storage. Value type: Board is copyable at zero risk.
    squares  [64]Piece
    occupied [64]bool

    // O(1) reverse index (piece identity → square). Populated by Place,
    // cleared by Remove. Used by the captured tray, UI diffing, and FEN export.
    posIndex map[uint16]Square

    // Castling rights, explicit (never derived from HasMoved after FEN import).
    WhiteKingside, WhiteQueenside, BlackKingside, BlackQueenside bool

    EnPassant    Square // meaningful only when HasEnPassant is true (a1 == 0 ambiguity)
    HasEnPassant bool

    HalfmoveClock uint16
    Fullmove      uint16

    // Derived caches, maintained incrementally.
    byColor [2][]Square // getAllPiecesOfColor, rebuilt-on-demand by PiecesOf
    kings   [2]Square   // valid only when kingPresent[color] is true
    kingPresent [2]bool

    Zobrist uint64 // incremental hash (piece-square table + side + rights + ep)
}
```

**Why not `map[Square]*Piece`:** pointers into a `[64]Piece` array are invalidated the moment the
board is copied (which happens constantly during legality filtering), producing aliasing bugs that
are invisible in tests until they are catastrophic. The design achieves the reference's *O(1)
lookup* guarantee with `occupied[64]bool` (occupancy), `posIndex` (identity), and the cached king
squares. This is recorded here so no implementer "optimizes" back into pointer aliasing.

```go
func NewBoard() *Board                 // empty, no kings
func ParseFEN(fen string) (*Board, error)
func (b *Board) FEN() string
func (b *Board) Clone() *Board
func (b *Board) At(s Square) Piece
func (b *Board) IsOccupied(s Square) bool
func (b *Board) IsEmpty(s Square) bool
func (b *Board) Place(s Square, p Piece) error       // rejects double-place
func (b *Board) Remove(s Square) Piece
func (b *Board) KingSquare(c Color) (Square, bool)
func (b *Board) PiecesOf(c Color) []Square           // copy, safe for callers
func (b *Board) Material(c Color) int
func (b *Board) IsAttacked(s Square, by Color) bool  // used by castling + check
func (b *Board) LegalMoves(c Color) []Move           // delegate to rules
```

### 4.1 FEN

Full six-field FEN. Parser must reject: wrong rank count, wrong file sums, >1 king per side,
pawns on rank 1/8, side-not-to-move already in check, invalid castling field, invalid en-passant
square, non-numeric clocks. Error type:

```go
type FENError struct { Field string; Detail string }
```

`Board.FEN()` emits `-` for empty en-passant and `-` for no castling rights.

Golden FEN corpus in `testdata/fen/`:
- start position
- Kiwipete (`r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1`)
- en-passant pin trap (`8/8/8/8/k1p4R/8/3P4/4K3 w - - 0 1`)
- promotion-ready, stalemate, checkmate positions
- round-trip property: `ParseFEN(b.FEN())` deep-equals `b` for the whole corpus.

---

## 5. Move Generation

### 5.1 Move flags

```go
type MoveFlag uint8
const (
    Quiet MoveFlag = iota
    Capture
    DoublePush
    EnPassant
    CastleKingside
    CastleQueenside
    Promotion        // combined with Promotion piece
)
func (m Move) UCI() string   // "e2e4", "e7e8q"
func (m Move) IsCapture() bool
func ParseUCI(s string) (Move, error)
```

### 5.2 Pseudo-legal generation per piece

| Piece | Generation |
|---|---|
| Pawn | forward 1 if empty; forward 2 from start rank if both empty (sets `DoublePush`, `EnPassant` square = midpoint); diagonal captures; en passant when `HasEnPassant` and target == ep square; promotion generates **four** moves (`q,r,b,n`) |
| Knight | 8 offsets, keep in-bounds, not own color |
| Bishop | 4 rays until blocked; include first enemy square |
| Rook | 4 orthogonal rays |
| Queen | union of rook + bishop rays |
| King | 8 adjacent squares + castling candidates |

Implementation notes:

- Rays use precomputed `rayTable[64][8][]Square` built once in `init()` — no allocation in the
  hot path (slice of squares is reused read-only).
- `pseudoMoves(b *Board, c Color) []Move` appends into a caller-provided slice with capacity 64;
  legal-move generation for a typical position allocates **zero** times after warm-up
  (verified by `BenchmarkLegalMoves` with `-benchmem`).
- Pawn direction: `dir := +1` for White, `-1` for Black. Because `a1 = 0` and `a8 = 56`,
  rank index increases from White's side to Black's side, so White advances with `rank + 1`.
  A one-square push is `sq + 8*dir`, a capture is `sq + 8*dir ± 1`.

### 5.3 Castling generation (pseudo-legal stage)

Castling is added only if all of:

1. `board` castling right for that side/flank is true;
2. king is on its home square (`e1`/`e8`) and rook on `h1`/`a1` (`h8`/`a8`) of the right color;
3. all squares between king and rook are empty (`f1,g1` / `b1,c1,d1`);
4. king's origin, transit, and destination are **not attacked** (checked in the legality stage
   for transit/destination; origin check is cheap and done here too);
5. king is not currently in check.

Generated flag distinguishes `CastleKingside`/`CastleQueenside`; the move is `e1→g1` / `e1→c1`
(king target), and the rook relocation is applied inside `Apply`, not represented as a second move.

### 5.4 En passant generation

Enabled only if the *last* move was a double pawn push (board state `HasEnPassant`), and the
capturing pawn is adjacent on the correct rank. The captured pawn sits on `(To.File, From.Rank)`
— **not** on `To` — and must be removed by `Apply`. En passant is generated pseudo-legally;
legality filtering (§6.2) handles the discovered-check case where capturing exposes the king along
the rank.

### 5.5 Promotion

Pawn reaching rank 7 (White) / rank 0 (Black) generates four distinct moves. `Apply` rejects
`Flag: Promotion` without a valid `Promotion ∈ {Queen, Rook, Bishop, Knight}` with
`ErrBadPromotion`, and rejects a promotion piece on a non-promotion move with `ErrUnexpectedPromotion`.

---

## 6. `StandardRules`: Legality, Check, Mate, Draws

### 6.1 Algorithm (make / unmake on a clone)

```
LegalMoves(g):
  out := []
  pseudo := generatePseudo(g.board, g.turn)
  for m in pseudo:
      if !wouldLeaveKingInCheck(g.board, m, g.turn): out = append(out, m)
  return out

wouldLeaveKingInCheck(b, m, mover):
  nb := b.Clone()
  nb.applyUnchecked(m)            // no validation, updates all indexes
  return nb.IsAttacked(nb.KingSquare(mover), mover.Opposite())
```

Cloning 64 pieces + a 64-bool array + small maps is ~200 ns; a full legal move list at depth 1 is
therefore ≲ 40 µs. This is **acceptable for a network chess server** (moves arrive at human speed)
and buys correctness. If perft benchmarks at TICKET-06 show >5 ms per position, swap to
make/unmake in place behind the same API — the tests stay identical. Document the chosen mode in
`rules.go` as `const legalityMode = cloneMode`.

### 6.2 Check, pins, and the tricky cases

`IsAttacked(sq, by)` must handle:

- **Pawns:** attack masks differ from move masks (white attacks `file±1, rank+1`).
- **Knights/king:** offset tables.
- **Sliding pieces:** cast rays; first blocker decides.
- **En passant discovered check:** after removing both pawns, re-test the king square. Covered by
  the clone-based filter automatically.
- **Castling through check:** transit square attacked test is done in `isLegalCastle`, which
  checks origin, transit, and destination against the *pre-move* board (removing the king from
  origin matters for the transit test on some positions — test with
  `r3k2r/8/8/8/8/8/8/R3K2R` variants).

### 6.3 Status

```go
type Status uint8
const (
    InProgress Status = iota
    Check
    Checkmate
    Stalemate
    DrawFiftyMove
    DrawThreefold
    DrawInsufficientMaterial
)
```

`Status()` evaluation order (matters for correctness of the wire `reason`):

1. If no legal moves:
   - king attacked → `Checkmate`
   - else → `Stalemate`
2. Else if `HalfmoveClock >= 100` → `DrawFiftyMove` (checked only on a claim in strict FIDE, but
   we auto-adjudicate for online play; documented deviation).
3. Else if position repeated 3× (Zobrist + side to move + castling + ep) → `DrawThreefold`.
4. Else if insufficient material → `DrawInsufficientMaterial`.
5. Else if king attacked → `Check`.
6. Else `InProgress`.

Insufficient material rules (v1, conservative):
`K vs K`, `K+B vs K`, `K+N vs K`, `K+B vs K+B` with bishops on same color squares.
Anything else is playable. (Explicitly documented as a v1 simplification; `K+N+N vs K` is not
auto-drawn because mate is possible with help.)

### 6.4 `Apply` contract

```go
type MoveResult struct {
    SAN        string
    UCI        string
    Captured   *Piece      // piece removed, if any (for the tray)
    Check      bool
    Status     Status
    Halfmove   uint16
    Fullmove   uint16
    Zobrist    uint64
}

func (r *StandardRules) Apply(g *Game, m Move) (MoveResult, error)
```

Errors are sentinel values (wrapped with `%w` for context):

```go
var (
    ErrIllegalMove        = errors.New("chess: illegal move")
    ErrNotYourTurn        = errors.New("chess: not your turn")
    ErrNoPiece            = errors.New("chess: no piece on origin")
    ErrOwnPieceOnTarget   = errors.New("chess: target occupied by own piece")
    ErrBadPromotion       = errors.New("chess: invalid promotion piece")
    ErrUnexpectedPromotion= errors.New("chess: promotion piece on non-promotion move")
    ErrGameOver           = errors.New("chess: game already finished")
    ErrBadSquare          = errors.New("chess: invalid square")
    ErrBadFEN             = errors.New("chess: invalid fen")
)
```

`Apply` mutates atomically: it first validates (legal list contains move), then performs the
unchecked application. On error the board is unchanged. This is tested with a
"board unchanged on every rejected move" table test.

### 6.5 `applyUnchecked` responsibilities

1. Move piece, set `HasMoved = true`.
2. Capture handling, including en-passant pawn removal.
3. Castling rook relocation.
4. Promotion replacement (new piece, `HasMoved = true`).
5. Update castling rights:
   - king moves → both rights for that color false;
   - rook moves from `a1/h1/a8/h8` → that side's right false;
   - rook captured on `a1/h1/a8/h8` → that side's right false.
6. Set/clear en-passant target (`DoublePush` only).
7. `HalfmoveClock = 0` on pawn move or capture, else `+1`.
8. `Fullmove++` after Black's move.
9. Update `occupied`, `posIndex`, `byColor`, king cache, Zobrist.
10. Push the new Zobrist into the repetition table (bounded to last 100 plies; full history kept
    in `Game` for PGN).

---

## 7. SAN / LAN

`internal/chess/san.go`:

```go
func (g *Game) SAN(m Move) string     // "Nf3", "exd5", "O-O", "e8=Q+", "Qxf7#"
func ParseSAN(g *Game, s string) (Move, error)  // needed by tests + client paste
```

Rules:

- Castling: `O-O` / `O-O-O` (letter O, not zero).
- Pawn captures: file of origin (`exd5`); en passant identical (`exd6`).
- Promotion: `=Q`, with check/mate suffix.
- Piece moves: letter + disambiguation (file if unique, else rank, else both) + `x` if capture +
  target + suffix.
- Suffix `+` for check, `#` for checkmate, determined from the *resulting* status.
- Disambiguation is computed against the other legal moves of the same piece type to the same
  target square.

LAN is the UCI string (`e2e4`, `e7e8q`), which is also what the wire carries. `history` on the wire
includes `san`, `uci`, and elapsed ms.

---

## 8. `Game` Wrapper

`Game` owns the board, rules, move history, and repetition table:

```go
type Game struct {
    board  *Board
    rules  Rules
    turn   Color
    hist   []AppliedMove   // {Move, SAN, Result, ClockAfterMS}
    start  *Board          // for PGN tagging
    status Status
}
type AppliedMove struct { Move Move; SAN string; At int64 }
```

`Snapshot()` produces the immutable DTO used by the transport layer:

```go
type Snapshot struct {
    FEN         string
    Turn        Color
    Status      Status
    Ply         int
    Check       bool
    LastMove    *Move
    LegalMoves  []string   // UCI strings
    Captured    map[Color][]PieceType
    History     []HistoryEntry   // SAN + UCI + ms
    Halfmove    uint16
    Fullmove    uint16
}
```

`Snapshot` is copied by value into the match layer, JSON-encoded there. **The engine never imports
`encoding/json`**; protocol structs own serialization.

---

## 9. Test Strategy (TICKET-04 … TICKET-06 exit gate)

### 9.1 Unit tables

| File | Covers |
|---|---|
| `position_test.go` | parse/format all 64, rejections |
| `piece_factory_test.go` | all 12 (type,color) combos, invalid types |
| `fen_test.go` | corpus round-trip, 20+ malformed FENs |
| `board_test.go` | place/remove/occupancy, king cache, attacked squares, clone independence |
| `movegen_test.go` | perft, castling rights matrix, en passant, promotions |
| `rules_test.go` | pins, discovered check, castling through check, mate/stalemate/draws |
| `san_test.go` | disambiguation corpus, round-trip SAN↔Move |
| `game_test.go` | scholar's mate, fool's mate, atomic rejection, repetition |

### 9.2 Perft gate

```go
func TestPerftStartPosition(t *testing.T) {
    // depth 1..5 => 20, 400, 8902, 197281, 4865609
}
func TestPerftKiwipete(t *testing.T) {
    // depth 1..3 => 48, 2039, 97862
}
```

Depth 4 start position must finish < 2 s on CI (`go test -run Perft -timeout 120s`). Depth 5 is
tagged `//go:build slow` and run nightly. Any perft mismatch is a release blocker.

### 9.3 Scholar's Mate (explicit acceptance test for TICKET-06)

Sequence (SAN): `1. e4 e5 2. Bc4 Nc6 3. Qh5 Nf6 4. Qxf7#`

```go
func TestScholarsMate(t *testing.T) {
    g := NewGame()
    seq := []string{"e4", "e5", "Bc4", "Nc6", "Qh5", "Nf6", "Qxf7#"}
    for i, san := range seq {
        m, err := ParseSAN(g, san)
        if err != nil { t.Fatalf("ply %d parse %q: %v", i+1, san, err) }
        res, err := g.Apply(m)
        if err != nil { t.Fatalf("ply %d apply %q: %v", i+1, san, err) }
        if i == len(seq)-1 {
            if res.Status != Checkmate { t.Fatalf("want checkmate, got %v", res.Status) }
            if res.SAN != "Qxf7#" { t.Fatalf("want Qxf7#, got %q", res.SAN) }
        }
    }
    if g.Status() != Checkmate { t.Fatal("status") }
    if g.FEN() != "r1bqkb1r/pppp1Qpp/2n2n2/4p3/2B1P3/8/PPPP1PPP/RNB1K1NR b KQkq - 0 4" {
        t.Fatalf("fen mismatch: %s", g.FEN())
    }
}
```

Verification command:

```bash
go test ./internal/chess -run 'TestScholarsMate|TestPerft|TestSAN' -v
```

### 9.4 Property / fuzz

- `FuzzParseSquare`, `FuzzParseFEN`, `FuzzParseSAN` — must never panic.
- Random-play property: from the start position, play 200 random legal moves; assert invariants
  after each (`exactly one king each side`, `occupied` matches `squares`, `posIndex` matches,
  `byColor` sorted-set equality, Zobrist equals recomputed-from-scratch hash).
- Clone independence: mutate a clone, original is byte-identical.

### 9.5 Benchmarks

```
BenchmarkLegalMoves       ~40 µs/op, 0 allocs (after warm)
BenchmarkApply            ~1.2 µs/op
BenchmarkFENRoundTrip     ~3 µs/op
```

---

## 10. Anti-Patterns Explicitly Rejected

| Temptation | Why rejected |
|---|---|
| Legal move gen by "try move on the live board and undo" | Half-mutated state on early return; use clone or strict unmake |
| Castling derived from `Piece.HasMoved` only | Wrong after rook returns home; rights must be explicit |
| `map[Square]*Piece` pointing into `[64]Piece` | Pointer invalidation on array copy |
| Client-side legality as authority | Cheating; server recomputes every move |
| `time.Now()` inside the engine | Kills determinism and testability |
| Panicking on bad input | Network input is hostile; return sentinel errors |

---

## 11. Traceability

| Requirement (reference notes) | Where satisfied |
|---|---|
| Factory pattern for pieces | §3.1 `piece_factory.go` |
| Board `[8][8]` + O(1) position lookup | §4 `squares` + `occupied` + `posIndex` |
| `findKing`, `getAllPiecesOfColor`, `isOccupied` | §4 `KingSquare`, `PiecesOf`, `IsOccupied` |
| `wouldMoveCauseCheck`, `isInCheck` | §6.1, §6.2 |
| `isCheckmate`, `isStalemate` | §6.3 |
| Castling, en passant, promotion | §5.3–5.5 |
| Scholar's Mate verification | §9.3 |
| Turn deque lives with the Match | `plans/02`, not here (engine is stateless about players) |
