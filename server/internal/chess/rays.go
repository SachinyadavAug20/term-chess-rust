package chess

// rayDir is a (file, rank) step direction.
type rayDir [2]int

var (
	// Rays[dir][square] lists the squares along that direction until the
	// board edge, in walking order. Used by slider move generation.
	Rays [8][64][]Square
	// KnightAttacks[square] lists the knight's target squares.
	KnightAttacks [64][]Square
	// KingAttacks[square] lists the eight adjacent squares.
	KingAttacks [64][]Square
	// PawnAttacks[color][square] lists the diagonal squares a pawn of that
	// color attacks.
	PawnAttacks [2][64][]Square
)

var dirs = [8]rayDir{
	{0, 1},   // N
	{1, 1},   // NE
	{1, 0},   // E
	{1, -1},  // SE
	{0, -1},  // S
	{-1, -1}, // SW
	{-1, 0},  // W
	{-1, 1},  // NW
}

// sliderRayDirs maps a slider piece type to the ray direction indices it uses.
var sliderRayDirs = [7][]int{
	None:   []int{},
	Pawn:   []int{},
	Knight: []int{},
	Bishop: []int{1, 3, 5, 7}, // NE, SE, SW, NW
	Rook:   []int{0, 2, 4, 6}, // N, E, S, W
	Queen:  []int{0, 1, 2, 3, 4, 5, 6, 7},
	King:   []int{},
}

func init() {
	for _, s := range AllSquares() {
		si := s.index()
		for d := range dirs {
			var ray []Square
			cur := s
			for {
				nxt := cur.Shift(dirs[d][0], dirs[d][1])
				if nxt == NoSquare {
					break
				}
				ray = append(ray, nxt)
				cur = nxt
			}
			Rays[d][si] = ray
		}
		// Knight attacks.
		var knight []Square
		for _, off := range [][2]int{{1, 2}, {2, 1}, {2, -1}, {1, -2},
			{-1, -2}, {-2, -1}, {-2, 1}, {-1, 2}} {
			if t := s.Shift(off[0], off[1]); t != NoSquare {
				knight = append(knight, t)
			}
		}
		KnightAttacks[si] = knight
		// King attacks.
		var king []Square
		for _, df := range []int{-1, 0, 1} {
			for _, dr := range []int{-1, 0, 1} {
				if df == 0 && dr == 0 {
					continue
				}
				if t := s.Shift(df, dr); t != NoSquare {
					king = append(king, t)
				}
			}
		}
		KingAttacks[si] = king
		// Pawn attacks.
		for c := 0; c < 2; c++ {
			var at []Square
			dir := Color(c).PawnDir()
			for _, df := range []int{-1, 1} {
				if t := s.Shift(df, dir); t != NoSquare {
					at = append(at, t)
				}
			}
			PawnAttacks[c][si] = at
		}
	}
}
