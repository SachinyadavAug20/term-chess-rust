package matchmaking

import "sort"

// FriendCodeMatching routes tickets to a match by shared friend room code.
// It pairs the two earliest-enqueued tickets for the first (lexicographic)
// room code that has at least two waiting tickets.
type FriendCodeMatching struct{}

var _ MatchingStrategy = FriendCodeMatching{}

func (FriendCodeMatching) FindMatch(pool []Ticket) (*Ticket, *Ticket, bool) {
	byCode := map[string][]Ticket{}
	for _, t := range pool {
		if t.RoomCode == "" {
			continue
		}
		byCode[t.RoomCode] = append(byCode[t.RoomCode], t)
	}
	if len(byCode) == 0 {
		return nil, nil, false
	}
	codes := make([]string, 0, len(byCode))
	for c := range byCode {
		codes = append(codes, c)
	}
	sort.Strings(codes)
	for _, c := range codes {
		tickets := byCode[c]
		if len(tickets) < 2 {
			continue
		}
		sort.Slice(tickets, func(i, j int) bool {
			return tickets[i].EnqueuedAt.Before(tickets[j].EnqueuedAt)
		})
		a, b := tickets[0], tickets[1]
		return &a, &b, true
	}
	return nil, nil, false
}
