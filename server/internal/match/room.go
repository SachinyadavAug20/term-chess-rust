package match

import (
	"crypto/rand"
	"encoding/binary"
	"errors"
	"strings"
	"time"

	"github.com/termchess/chess/server/internal/matchmaking"
)

var (
	ErrRoomNotFound = errors.New("room not found")
	ErrRoomExpired  = errors.New("room expired")
	ErrRoomFull     = errors.New("room full")
	ErrSelfJoin     = errors.New("cannot join your own room")
)

const (
	friendRoomCodeLen = 6
	friendRoomTTL     = 15 * time.Minute
	crockford         = "0123456789ABCDEFGHJKMNPQRSTVWXYZ"
)

// FriendRoom is a time-limited room that two friends can join to play each
// other. A room holds exactly two players.
type FriendRoom struct {
	code        string
	creator     UserID
	opponent    UserID
	timeControl matchmaking.TimeControl
	rated       bool
	createdAt   time.Time
	expiresAt   time.Time
	state       roomState
}

type roomState int

const (
	roomWaiting roomState = iota
	roomPlaying
	roomExpired
)

// generateRoomCode returns a 6-char Crockford base32 code.
func generateRoomCode() (string, error) {
	b := make([]byte, 4)
	if _, err := rand.Read(b); err != nil {
		return "", err
	}
	v := binary.BigEndian.Uint32(b) & 0x3fffffff // 30 bits = 6 chars x 5 bits
	var sb strings.Builder
	sb.Grow(friendRoomCodeLen)
	for i := friendRoomCodeLen - 1; i >= 0; i-- {
		sb.WriteByte(crockford[v>>uint(i*5)&0x1f])
	}
	return sb.String(), nil
}

// IsExpired reports whether the room's TTL has elapsed.
func (r *FriendRoom) IsExpired(now time.Time) bool {
	return now.After(r.expiresAt)
}
