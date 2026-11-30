package protocol

import (
	"encoding/json"
	"fmt"
)

// Version is the supported protocol major version.
const Version = 1

// Envelope is the wire frame shared by clients and servers.
//
// Every frame is exactly: { "v": 1, "id": "...", "type": "...", "ts": ..., "payload": { } }
// `id` and `ts` are optional; `id` is echoed by the server when replying to a client request.
type Envelope struct {
	V       int             `json:"v"`
	ID      string          `json:"id,omitempty"`
	Type    string          `json:"type"`
	TS      int64           `json:"ts,omitempty"`
	Payload json.RawMessage `json:"payload"`
}

// DecodeEnvelope parses a raw frame into an Envelope without interpreting the payload.
func DecodeEnvelope(data []byte) (Envelope, error) {
	var env Envelope
	if err := json.Unmarshal(data, &env); err != nil {
		return Envelope{}, fmt.Errorf("decode envelope: %w", err)
	}
	return env, nil
}

// Encode marshals the envelope back to wire bytes. Field order is deterministic, so
// re-encoding a parsed envelope is byte-stable for fixtures authored in field order.
func (env Envelope) Encode() ([]byte, error) {
	return json.Marshal(env)
}

// ValidateVersion rejects any major version other than v1 with unsupported_version.
func ValidateVersion(env Envelope) error {
	if env.V != Version {
		return UnsupportedVersionError(env.ID)
	}
	return nil
}

// ReEncode decodes a frame and re-encodes it, returning the canonical bytes. Unknown
// fields are dropped by the decoder, so re-encoding is idempotent.
func ReEncode(data []byte) ([]byte, error) {
	env, err := DecodeEnvelope(data)
	if err != nil {
		return nil, err
	}
	return env.Encode()
}
