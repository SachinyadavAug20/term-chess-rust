package ws

import "strings"

// OriginAllowed reports whether the request Origin is acceptable given the
// configured allowed origin. "*" allows every origin; empty allowed means no
// origin restriction is enforced.
func OriginAllowed(origin, allowed string) bool {
	if allowed == "" || allowed == "*" {
		return true
	}
	if origin == "" {
		return true
	}
	return strings.EqualFold(origin, allowed)
}
