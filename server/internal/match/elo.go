package match

import "math"

// KFactor returns the Elo K-factor for a rating: 40 (new), 32 (established),
// 16 (master).
func KFactor(rating int) int {
	switch {
	case rating < 1200:
		return 40
	case rating < 2000:
		return 32
	default:
		return 16
	}
}

// expectedScore returns the expected score for the player with ratingA
// against ratingB.
func expectedScore(ratingA, ratingB int) float64 {
	return 1.0 / (1.0 + math.Pow(10, float64(ratingB-ratingA)/400.0))
}

// rounded returns the nearest integer (half away from zero).
func rounded(x float64) int {
	if x < 0 {
		return int(math.Ceil(x - 0.5))
	}
	return int(math.Floor(x + 0.5))
}

// EloUpdate computes the new ratings for A and B after A scores scoreA
// (1 win, 0.5 draw, 0 loss). Ratings are floored at 100. The update is
// zero-sum so deltaA+deltaB is always 0.
func EloUpdate(ratingA, ratingB int, scoreA float64) (int, int) {
	k := KFactor((ratingA + ratingB) / 2)
	ea := expectedScore(ratingA, ratingB)
	eb := 1.0 - ea
	sa := scoreA
	sb := 1.0 - scoreA
	deltaA := rounded(float64(k) * (sa - ea))
	deltaB := rounded(float64(k) * (sb - eb))
	newA := ratingA + deltaA
	if newA < 100 {
		newA = 100
	}
	newB := ratingB + deltaB
	if newB < 100 {
		newB = 100
	}
	return newA, newB
}
