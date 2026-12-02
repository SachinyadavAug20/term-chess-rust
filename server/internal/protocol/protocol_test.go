package protocol

import (
	"encoding/json"
	"os"
	"path/filepath"
	"reflect"
	"strings"
	"testing"
)

func fixtureDir(t *testing.T) string {
	t.Helper()
	dir, err := filepath.Abs(filepath.Join("..", "..", "..", "protocol", "fixtures"))
	if err != nil {
		t.Fatal(err)
	}
	return dir
}

func loadFixture(t *testing.T, name string) []byte {
	t.Helper()
	data, err := os.ReadFile(filepath.Join(fixtureDir(t), name))
	if err != nil {
		t.Fatalf("read fixture %s: %v", name, err)
	}
	return data
}

func jsonKeys(data []byte) (map[string]bool, error) {
	var v map[string]json.RawMessage
	if err := json.Unmarshal(data, &v); err != nil {
		return nil, err
	}
	keys := make(map[string]bool, len(v))
	for k := range v {
		keys[k] = true
	}
	return keys, nil
}

func structFieldKeys(v interface{}) map[string]bool {
	typ := reflect.TypeOf(v)
	if typ.Kind() == reflect.Ptr {
		typ = typ.Elem()
	}
	keys := make(map[string]bool, typ.NumField())
	for i := 0; i < typ.NumField(); i++ {
		f := typ.Field(i)
		tag := f.Tag.Get("json")
		if tag == "" || tag == "-" {
			continue
		}
		name := strings.Split(tag, ",")[0]
		if name == "" {
			name = f.Name
		}
		keys[name] = true
	}
	return keys
}

func TestParseAllFixtures(t *testing.T) {
	cases := []struct {
		name   string
		decode func([]byte) error
	}{
		{"auth.request.json", func(d []byte) error { _, err := DecodeClientMsg(d); return err }},
		{"make_move.request.json", func(d []byte) error { _, err := DecodeClientMsg(d); return err }},
		{"auth_ok.response.json", func(d []byte) error { _, err := DecodeServerEvent(d); return err }},
		{"board_state_sync.response.json", func(d []byte) error { _, err := DecodeServerEvent(d); return err }},
		{"chat_broadcast.response.json", func(d []byte) error { _, err := DecodeServerEvent(d); return err }},
		{"game_over.response.json", func(d []byte) error { _, err := DecodeServerEvent(d); return err }},
	}
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			data := loadFixture(t, c.name)
			if err := c.decode(data); err != nil {
				t.Fatalf("decode %s: %v", c.name, err)
			}
		})
	}
}

func TestEnvelopeKeySet(t *testing.T) {
	want := map[string]bool{"v": true, "id": true, "type": true, "ts": true, "payload": true}
	got := structFieldKeys(Envelope{})
	if !reflect.DeepEqual(got, want) {
		t.Fatalf("envelope keys = %v, want %v", got, want)
	}
	data := loadFixture(t, "auth.request.json")
	keys, err := jsonKeys(data)
	if err != nil {
		t.Fatal(err)
	}
	if !reflect.DeepEqual(keys, want) {
		t.Fatalf("fixture envelope keys = %v, want %v", keys, want)
	}
}

func TestClientPayloadKeySetsMatchSpec(t *testing.T) {
	cases := []struct {
		name string
		v    interface{}
		want map[string]bool
	}{
		{"auth", Auth{}, map[string]bool{"username": true, "password": true, "token": true, "client": true}},
		{"queue_join", QueueJoin{}, map[string]bool{"time_control": true, "rated": true, "allow_bot_fallback": true}},
		{"create_friend_room", CreateFriendRoom{}, map[string]bool{"time_control": true, "color_pref": true, "rated": true}},
		{"join_friend_room", JoinFriendRoom{}, map[string]bool{"code": true}},
		{"make_move", MakeMove{}, map[string]bool{"match_id": true, "from": true, "to": true, "promotion": true}},
		{"send_chat", SendChat{}, map[string]bool{"match_id": true, "text": true}},
		{"resign", Resign{}, map[string]bool{"match_id": true}},
		{"queue_leave", QueueLeave{}, map[string]bool{}},
		{"resume_match", ResumeMatch{}, map[string]bool{"match_id": true}},
		{"create_bot_match", CreateBotMatch{}, map[string]bool{"legend_id": true, "time_control": true, "color_pref": true, "rated": true}},
		{"request_draw", RequestDraw{}, map[string]bool{"match_id": true}},
		{"accept_draw", AcceptDraw{}, map[string]bool{"match_id": true}},
		{"decline_draw", DeclineDraw{}, map[string]bool{"match_id": true}},
		{"spectate", Spectate{}, map[string]bool{"code": true}},
		{"ping", Ping{}, map[string]bool{}},
	}
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			if got := structFieldKeys(c.v); !reflect.DeepEqual(got, c.want) {
				t.Fatalf("keys = %v, want %v", got, c.want)
			}
		})
	}
}

func TestServerPayloadKeySetsMatchSpec(t *testing.T) {
	cases := []struct {
		name string
		v    interface{}
		want map[string]bool
	}{
		{"match_found", MatchFound{}, map[string]bool{"match_id": true, "rated": true, "color": true, "you": true, "opponent": true, "time_control": true, "started_at": true}},
		{"board_state_sync", BoardStateSync{}, map[string]bool{"match_id": true, "fen": true, "turn": true, "status": true, "ply": true, "check": true, "last_move": true, "legal_moves": true, "clocks": true, "captured": true, "history": true, "players": true, "can_draw": true}},
		{"chat_broadcast", ChatBroadcast{}, map[string]bool{"match_id": true, "from": true, "from_username": true, "text": true, "seq": true, "at": true, "system": true}},
		{"game_over", GameOver{}, map[string]bool{"match_id": true, "result": true, "reason": true, "winner": true, "rating_delta": true, "new_ratings": true, "final_fen": true, "pgn": true, "ended_at": true}},
		{"error", ErrorEvent{}, map[string]bool{"code": true, "message": true, "msg_id": true, "fatal": true}},
		{"friend_room_created", FriendRoomCreated{}, map[string]bool{"code": true, "expires_at": true, "share_text": true, "time_control": true}},
		{"friend_room_joined", FriendRoomJoined{}, map[string]bool{"code": true, "opponent": true}},
		{"move_applied", MoveApplied{}, map[string]bool{"san": true, "uci": true, "ply": true, "clock_after": true}},
		{"opponent_disconnected", OpponentDisconnected{}, map[string]bool{"grace_ms": true, "deadline": true}},
		{"opponent_reconnected", OpponentReconnected{}, map[string]bool{"user_id": true}},
		{"draw_offer", DrawOffer{}, map[string]bool{"from": true, "expires_in_ms": true}},
		{"server_notice", ServerNotice{}, map[string]bool{"level": true, "text": true}},
		{"pong", Pong{}, map[string]bool{"echo_ts": true}},
	}
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			if got := structFieldKeys(c.v); !reflect.DeepEqual(got, c.want) {
				t.Fatalf("keys = %v, want %v", got, c.want)
			}
		})
	}
}

func TestUnknownTypeReturnsTypedError(t *testing.T) {
	frame := []byte(`{"v":1,"id":"c-1","type":"not_a_message","payload":{}}`)
	_, err := DecodeClientMsg(frame)
	if err == nil {
		t.Fatal("expected error for unknown type")
	}
	pe, ok := err.(*ProtocolError)
	if !ok {
		t.Fatalf("expected *ProtocolError, got %T", err)
	}
	if pe.Code != ErrBadRequest {
		t.Fatalf("expected bad_request, got %s", pe.Code)
	}
}

func TestUnsupportedVersion(t *testing.T) {
	frame := []byte(`{"v":2,"id":"c-1","type":"auth","payload":{}}`)
	_, err := DecodeClientMsg(frame)
	if err == nil {
		t.Fatal("expected error for v:2")
	}
	pe, ok := err.(*ProtocolError)
	if !ok || pe.Code != ErrUnsupportedVersion {
		t.Fatalf("expected unsupported_version, got %v", err)
	}
}

func TestUnknownFieldsIgnored(t *testing.T) {
	frame := []byte(`{"v":1,"id":"c-1","type":"auth","ts":123,"payload":{"username":"sachin","client":"termchess","unknown_field":"ignore_me"}}`)
	msg, err := DecodeClientMsg(frame)
	if err != nil {
		t.Fatalf("decode with unknown field: %v", err)
	}
	if _, ok := msg.Payload.(Auth); !ok {
		t.Fatalf("expected Auth payload, got %T", msg.Payload)
	}
	// Re-encode: unknown field must be dropped.
	env := msg.Envelope
	payload, _ := json.Marshal(msg.Payload)
	env.Payload = payload
	out, _ := env.Encode()
	var re map[string]json.RawMessage
	if err := json.Unmarshal(out, &re); err != nil {
		t.Fatal(err)
	}
	if _, ok := re["unknown_field"]; ok {
		t.Fatal("unknown field was not dropped on re-encode")
	}
}

func TestServerEventRoundTripByteStable(t *testing.T) {
	serverFixtures := []string{
		"auth_ok.response.json",
		"board_state_sync.response.json",
		"chat_broadcast.response.json",
		"game_over.response.json",
	}
	for _, f := range serverFixtures {
		t.Run(f, func(t *testing.T) {
			orig := loadFixture(t, f)
			ev, err := DecodeServerEvent(orig)
			if err != nil {
				t.Fatalf("decode %s: %v", f, err)
			}
			re, err := EncodeServerEvent(*ev)
			if err != nil {
				t.Fatalf("re-encode %s: %v", f, err)
			}
			if string(re) != strings.TrimRight(string(orig), "\n") {
				t.Fatalf("byte-stable re-encode failed for %s\norig: %s\nnew:  %s", f, string(orig), string(re))
			}
		})
	}
}
