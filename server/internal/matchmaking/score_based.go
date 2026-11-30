package matchmaking

import (
	"sort"
	"time"
)

// ScoreBasedMatching pairs queued tickets by rating proximity using dynamic
// tolerance expansion. It never mixes rated with unrated players or different
// time controls, picks the smallest rating delta, and breaks ties on earliest
// enqueue then lexicographic user ID. The input pool is left unchanged.
//
// The smallest rating delta between any two tickets is always between two
// adjacent tickets in rating-sorted order, so the common case is an O(n)
// scan of adjacent pairs; a full O(n*window) scan only runs as a fallback
// when no adjacent pair is tolerance-valid.
type ScoreBasedMatching struct{}

var _ MatchingStrategy = ScoreBasedMatching{}

type groupKey struct {
	timeControl TimeControl
	rated       bool
}

func (s ScoreBasedMatching) FindMatch(pool []Ticket) (*Ticket, *Ticket, bool) {
	n := len(pool)
	if n < 2 {
		return nil, nil, false
	}
	now := time.Now()
	groups := map[groupKey][]int{}
	for i := range pool {
		groups[groupKey{pool[i].TimeControl, pool[i].Rated}] = append(groups[groupKey{pool[i].TimeControl, pool[i].Rated}], i)
	}
	bestI, bestJ := -1, -1
	bestDelta := -1
	bestMinEnq := time.Time{}
	bestIDStr := ""
	for _, idxs := range groups {
		if len(idxs) < 2 {
			continue
		}
		// Sort the group's own slice in place; we own it.
		sort.Slice(idxs, func(a, b int) bool { return pool[idxs[a]].Rating < pool[idxs[b]].Rating })
		i, j, d, ok := s.bestAdjacent(idxs, pool, now)
		if !ok {
			continue
		}
		ti, tj := pool[i], pool[j]
		minEnq := ti.EnqueuedAt
		if tj.EnqueuedAt.Before(minEnq) {
			minEnq = tj.EnqueuedAt
		}
		idA, idB := ti.UserID, tj.UserID
		if idA > idB {
			idA, idB = idB, idA
		}
		idStr := idA + "|" + idB
		if bestDelta < 0 || d < bestDelta ||
			(d == bestDelta && minEnq.Before(bestMinEnq)) ||
			(d == bestDelta && minEnq.Equal(bestMinEnq) && idStr < bestIDStr) {
			bestDelta = d
			bestMinEnq = minEnq
			bestIDStr = idStr
			bestI, bestJ = i, j
		}
	}
	if bestI < 0 {
		return s.fallback(pool, now)
	}
	a, b := pool[bestI], pool[bestJ]
	return &a, &b, true
}

func (s ScoreBasedMatching) bestAdjacent(order []int, pool []Ticket, now time.Time) (int, int, int, bool) {
	bestI, bestJ := -1, -1
	bestDelta := -1
	bestMinEnq := time.Time{}
	bestIDStr := ""
	for k := 0; k+1 < len(order); k++ {
		i, j := order[k], order[k+1]
		ti, tj := pool[i], pool[j]
		if ti.TimeControl != tj.TimeControl || ti.Rated != tj.Rated {
			continue
		}
		d := tj.Rating - ti.Rating
		if d < 0 {
			d = -d
		}
		wi := now.Sub(ti.EnqueuedAt).Nanoseconds()
		wj := now.Sub(tj.EnqueuedAt).Nanoseconds()
		wait := wi
		if wj > wait {
			wait = wj
		}
		if d > toleranceNanos(wait) {
			continue
		}
		idA, idB := ti.UserID, tj.UserID
		if idA > idB {
			idA, idB = idB, idA
		}
		idStr := idA + "|" + idB
		minEnq := ti.EnqueuedAt
		if tj.EnqueuedAt.Before(minEnq) {
			minEnq = tj.EnqueuedAt
		}
		if bestDelta < 0 || d < bestDelta ||
			(d == bestDelta && minEnq.Before(bestMinEnq)) ||
			(d == bestDelta && minEnq.Equal(bestMinEnq) && idStr < bestIDStr) {
			bestDelta = d
			bestMinEnq = minEnq
			bestIDStr = idStr
			bestI, bestJ = i, j
		}
	}
	if bestI < 0 {
		return -1, -1, -1, false
	}
	return bestI, bestJ, bestDelta, true
}

// toleranceNanos returns the rating tolerance for a wait expressed in
// nanoseconds, using integer arithmetic only.
func toleranceNanos(waitNanos int64) int {
	tol := 100 + int(waitNanos/100000000) // 1e8 ns per rating point (0.1s)
	switch {
	case tol < 100:
		return 100
	case tol > 800:
		return 800
	default:
		return tol
	}
}

func (s ScoreBasedMatching) fallback(pool []Ticket, now time.Time) (*Ticket, *Ticket, bool) {
	n := len(pool)
	bestI, bestJ := -1, -1
	bestDelta := -1
	bestMinEnq := time.Time{}
	bestIDStr := ""
	for i := 0; i < n; i++ {
		ti := pool[i]
		wi := now.Sub(ti.EnqueuedAt).Nanoseconds()
		for j := i + 1; j < n; j++ {
			tj := pool[j]
			if ti.TimeControl != tj.TimeControl || ti.Rated != tj.Rated {
				continue
			}
			d := tj.Rating - ti.Rating
			if d < 0 {
				d = -d
			}
			if d > MaxTolerance {
				continue
			}
			if bestDelta >= 0 && d > bestDelta {
				continue
			}
			wj := now.Sub(tj.EnqueuedAt).Nanoseconds()
			wait := wi
			if wj > wait {
				wait = wj
			}
			if d > toleranceNanos(wait) {
				continue
			}
			idA, idB := ti.UserID, tj.UserID
			if idA > idB {
				idA, idB = idB, idA
			}
			idStr := idA + "|" + idB
			minEnq := ti.EnqueuedAt
			if tj.EnqueuedAt.Before(minEnq) {
				minEnq = tj.EnqueuedAt
			}
			if bestDelta < 0 || d < bestDelta ||
				(d == bestDelta && minEnq.Before(bestMinEnq)) ||
				(d == bestDelta && minEnq.Equal(bestMinEnq) && idStr < bestIDStr) {
				bestDelta = d
				bestMinEnq = minEnq
				bestIDStr = idStr
				bestI, bestJ = i, j
			}
		}
	}
	if bestI < 0 {
		return nil, nil, false
	}
	a, b := pool[bestI], pool[bestJ]
	return &a, &b, true
}
