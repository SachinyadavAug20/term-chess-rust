package matchmaking

import (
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

// sortIndicesByRating sorts order in place by pool rating (quicksort, no
// reflection overhead).
func sortIndicesByRating(pool []Ticket, order []int) {
	var quicksort func(lo, hi int)
	quicksort = func(lo, hi int) {
		if lo >= hi {
			return
		}
		pivot := pool[order[hi]].Rating
		i := lo
		for j := lo; j < hi; j++ {
			if pool[order[j]].Rating < pivot {
				order[i], order[j] = order[j], order[i]
				i++
			}
		}
		order[i], order[hi] = order[hi], order[i]
		quicksort(lo, i-1)
		quicksort(i+1, hi)
	}
	quicksort(0, len(order)-1)
}

func (s ScoreBasedMatching) FindMatch(pool []Ticket) (*Ticket, *Ticket, bool) {
	n := len(pool)
	if n < 2 {
		return nil, nil, false
	}
	now := time.Now()
	waits := make([]int64, n)
	for i := range pool {
		waits[i] = now.Sub(pool[i].EnqueuedAt).Nanoseconds()
	}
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
		order := append([]int(nil), idxs...)
		sortIndicesByRating(pool, order)
		i, j, d, ok := s.bestAdjacent(order, pool, waits, now)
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
		return s.fallback(pool, waits, now)
	}
	a, b := pool[bestI], pool[bestJ]
	return &a, &b, true
}

func (s ScoreBasedMatching) bestAdjacent(order []int, pool []Ticket, waits []int64, now time.Time) (int, int, int, bool) {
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
		wi := waits[i]
		wj := waits[j]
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

func tieBetter(pool []Ticket, i, j, bestI, bestJ int, bestMinEnq time.Time, bestIDStr string) bool {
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
	if minEnq.Before(bestMinEnq) {
		return true
	}
	if minEnq.Equal(bestMinEnq) && idStr < bestIDStr {
		return true
	}
	return false
}

func (s ScoreBasedMatching) fallback(pool []Ticket, waits []int64, now time.Time) (*Ticket, *Ticket, bool) {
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
