package store

import (
	"crypto/hmac"
	"crypto/rand"
	"crypto/sha256"
	"crypto/subtle"
	"encoding/base64"
	"encoding/json"
	"fmt"
	"strconv"
	"strings"
	"time"

	"golang.org/x/crypto/argon2"
)

// Argon2id parameters: t=3, m=64MiB, p=4.
const (
	argonTime    uint32 = 3
	argonMemory  uint32 = 64 * 1024 // 64 MiB in KiB
	argonThreads uint8  = 4
	argonKeyLen  uint32 = 32
	argonSaltLen        = 16
)

// Session token parameters.
const (
	sessionExpiry = 30 * 24 * time.Hour // 30 days
)

// HashPassword returns an Argon2id hash encoded as a PHC string.
func HashPassword(password string) (string, error) {
	salt := make([]byte, argonSaltLen)
	if _, err := rand.Read(salt); err != nil {
		return "", err
	}
	hash := argon2.IDKey([]byte(password), salt, argonTime, argonMemory, argonThreads, argonKeyLen)
	return fmt.Sprintf("$argon2id$v=%d$m=%d,t=%d,p=%d$%s$%s",
		argon2.Version, argonMemory, argonTime, argonThreads,
		base64.RawStdEncoding.EncodeToString(salt),
		base64.RawStdEncoding.EncodeToString(hash)), nil
}

// checkPassword verifies password against an encoded PHC hash in constant time.
// Encoding errors return false so unknown-user and bad-password are
// indistinguishable at the store boundary.
func checkPassword(password, encoded string) bool {
	parts := strings.Split(encoded, "$")
	if len(parts) != 6 || parts[1] != "argon2id" {
		return false
	}
	params := strings.Split(parts[3], ",")
	if len(params) != 3 {
		return false
	}
	var m, t int
	var p int
	if _, err := fmt.Sscanf(params[0], "m=%d", &m); err != nil {
		return false
	}
	if _, err := fmt.Sscanf(params[1], "t=%d", &t); err != nil {
		return false
	}
	if _, err := fmt.Sscanf(params[2], "p=%d", &p); err != nil {
		return false
	}
	salt, err := base64.RawStdEncoding.DecodeString(parts[4])
	if err != nil {
		return false
	}
	expected, err := base64.RawStdEncoding.DecodeString(parts[5])
	if err != nil {
		return false
	}
	computed := argon2.IDKey([]byte(password), salt, uint32(t), uint32(m), uint8(p), uint32(len(expected)))
	return subtle.ConstantTimeCompare(computed, expected) == 1
}

// sessionClaims is the signed payload of a session token: {uid, exp, jti}.
type sessionClaims struct {
	UID string `json:"uid"`
	EXP int64  `json:"exp"` // unix milliseconds
	JTI string `json:"jti"`
}

// newSessionToken signs claims with HMAC-SHA256 and returns "payload.signature".
func newSessionToken(secret []byte, claims sessionClaims) (string, error) {
	payload, err := json.Marshal(claims)
	if err != nil {
		return "", err
	}
	mac := hmac.New(sha256.New, secret)
	mac.Write(payload)
	sig := mac.Sum(nil)
	return base64.RawURLEncoding.EncodeToString(payload) + "." + base64.RawURLEncoding.EncodeToString(sig), nil
}

// parseSessionToken verifies the HMAC in constant time and decodes the claims.
// It returns ErrSessionInvalid on any tampering or malformed token.
func parseSessionToken(secret []byte, token string) (sessionClaims, error) {
	parts := strings.SplitN(token, ".", 2)
	if len(parts) != 2 {
		return sessionClaims{}, ErrSessionInvalid
	}
	payload, err := base64.RawURLEncoding.DecodeString(parts[0])
	if err != nil {
		return sessionClaims{}, ErrSessionInvalid
	}
	sig, err := base64.RawURLEncoding.DecodeString(parts[1])
	if err != nil {
		return sessionClaims{}, ErrSessionInvalid
	}
	mac := hmac.New(sha256.New, secret)
	mac.Write(payload)
	expected := mac.Sum(nil)
	if subtle.ConstantTimeCompare(sig, expected) != 1 {
		return sessionClaims{}, ErrSessionInvalid
	}
	var claims sessionClaims
	if err := json.Unmarshal(payload, &claims); err != nil {
		return sessionClaims{}, ErrSessionInvalid
	}
	if claims.UID == "" || claims.JTI == "" || claims.EXP == 0 {
		return sessionClaims{}, ErrSessionInvalid
	}
	return claims, nil
}

// newJti returns a cryptographically random session identifier (hex).
func newJti() (string, error) {
	b := make([]byte, 16)
	if _, err := rand.Read(b); err != nil {
		return "", err
	}
	return strconv.FormatUint(bytesToUint(b), 16), nil
}

func bytesToUint(b []byte) uint64 {
	var u uint64
	for i := range b {
		u = u<<8 + uint64(b[i])
	}
	return u
}
