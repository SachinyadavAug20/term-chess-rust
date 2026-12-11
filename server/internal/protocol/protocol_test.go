package protocol

import (
	"encoding/json"
	"testing"
)

// TestEnvelopeRoundTrip verifies that a v1 envelope round-trips through JSON.
func TestEnvelopeRoundTrip(t *testing.T) {
	orig := ClientMsg{
		Envelope: Envelope{
			V:    1,
			ID:   strPtr("c-000001"),
			Type: TypeAuth,
			TS:   int64Ptr(1764500000123),
		},
		Payload: json.RawMessage(`{"username":"alice","password":"s3cr3t"}`),
	}

	data, err := json.Marshal(orig)
	if err != nil {
		t.Fatalf("marshal: %v", err)
	}

	var decoded ClientMsg
	if err := json.Unmarshal(data, &decoded); err != nil {
		t.Fatalf("unmarshal: %v", err)
	}

	if decoded.V != 1 {
		t.Errorf("v = %d, want 1", decoded.V)
	}
	if decoded.ID == nil || *decoded.ID != "c-000001" {
		t.Errorf("id = %v, want c-000001", decoded.ID)
	}
	if decoded.Type != TypeAuth {
		t.Errorf("type = %q, want %q", decoded.Type, TypeAuth)
	}
}

// TestClientTypes lists all known client message types.
func TestClientTypes(t *testing.T) {
	types := ClientTypes()
	expected := []string{
		TypeHello, TypeAuth, TypeQueueJoin, TypeQueueLeave,
		TypeCreateFriendRoom, TypeJoinFriendRoom,
		TypeMakeMove, TypeSendChat, TypeResign,
		TypeResumeMatch, TypeRequestDraw, TypeAcceptDraw,
		TypeDeclineDraw, TypeCreateBotMatch, TypePing,
		TypeDrawOffer,
	}
	if len(types) != len(expected) {
		t.Errorf("got %d client types, want %d", len(types), len(expected))
	}
	for i, et := range expected {
		if types[i] != et {
			t.Errorf("types[%d] = %q, want %q", i, types[i], et)
		}
	}
}

// TestServerTypes lists all known server event types.
func TestServerTypes(t *testing.T) {
	types := ServerTypes()
	expected := []string{
		TypeWelcome, TypeAuthOK, TypeQueueStatus, TypeMatchFound,
		TypeBoardStateSync, TypeChatBroadcast, TypeGameOver,
		TypeError, TypeServerNotice, TypeOpponentReconnected,
		TypePong, TypeFriendRoomCreated, TypeFriendRoomJoined,
	}
	if len(types) != len(expected) {
		t.Errorf("got %d server types, want %d", len(types), len(expected))
	}
	for i, et := range expected {
		if types[i] != et {
			t.Errorf("types[%d] = %q, want %q", i, types[i], et)
		}
	}
}

// TestDispatchUnknownType returns an error for unknown message types.
func TestDispatchUnknownType(t *testing.T) {
	codec := NewCodec()
	_, err := codec.Dispatch(ClientMsg{Envelope: Envelope{Type: "unknown_type"}})
	if err == nil {
		t.Fatal("expected error for unknown type")
	}
	if err.Error() != "bad_request: unknown message type: \"unknown_type\"" {
		t.Errorf("unexpected error: %v", err)
	}
}

// TestDispatchKnownTypes accepts all known types.
func TestDispatchKnownTypes(t *testing.T) {
	codec := NewCodec()
	for _, typ := range ClientTypes() {
		_, err := codec.Dispatch(ClientMsg{Envelope: Envelope{Type: typ}})
		if err != nil {
			t.Errorf("Dispatch(%q) failed: %v", typ, err)
		}
	}
}

// TestErrorRegistry checks error codes are unique and non-empty.
func TestErrorRegistry(t *testing.T) {
	codes := []ErrorCode{
		ErrUnsupportedVersion, ErrNotYourTurn, ErrIllegalMove,
		ErrRateLimited, ErrUnauthorized, ErrBadRequest,
		ErrRoomNotFound, ErrRoomFull, ErrRoomExpired,
		ErrCannotJoinOwnRoom, ErrChatRateLimited,
	}
	seen := make(map[ErrorCode]bool)
	for _, code := range codes {
		if code == "" {
			t.Fatal("empty error code")
		}
		if seen[code] {
			t.Fatalf("duplicate error code: %s", code)
		}
		seen[code] = true
	}
}

func strPtr(s string) *string { return &s }
func int64Ptr(i int64) *int64 { return &i }
