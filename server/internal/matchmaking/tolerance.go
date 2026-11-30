package matchmaking

import "time"

// ToleranceFor returns the rating tolerance (±) for a given wait time in
// seconds. It expands linearly from ±100 at 0s to ±800 at 70s:
// 0s → 100, 5s → 150, 30s → 400, 70s → 800.
func ToleranceFor(waitSeconds float64) int {
	tol := 100 + int(waitSeconds*10)
	switch {
	case tol < 100:
		return 100
	case tol > 800:
		return 800
	default:
		return tol
	}
}

// MaxTolerance is the widest rating spread the matcher will ever accept.
const MaxTolerance = 800

var _ = time.Second

// toleranceNanos returns the rating tolerance for a wait expressed in
// nanoseconds, using integer arithmetic only.
func toleranceNanos(waitNanos int64) int {
	tol := 100 + int(waitNanos/100000000) // 1e8 ns per rating point (0.1 s)
	switch {
	case tol < 100:
		return 100
	case tol > 800:
		return 800
	default:
		return tol
	}
}
