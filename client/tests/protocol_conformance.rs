use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use termchess::protocol::{ClientMsg, Envelope, ServerEvent};

fn fixture_dir() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("protocol")
        .join("fixtures")
}

fn load(name: &str) -> Vec<u8> {
    fs::read(fixture_dir().join(name)).unwrap_or_else(|e| panic!("read {name}: {e}"))
}

fn keys_of(value: &Value) -> BTreeSet<String> {
    match value {
        Value::Object(m) => m.keys().cloned().map(|k| k.to_string()).collect(),
        _ => BTreeSet::new(),
    }
}

#[test]
fn parse_every_fixture() {
    let client_fixtures = ["auth.request.json", "make_move.request.json"];
    let server_fixtures = [
        "auth_ok.response.json",
        "board_state_sync.response.json",
        "chat_broadcast.response.json",
        "game_over.response.json",
    ];
    for name in client_fixtures {
        let data = load(name);
        let env = Envelope::decode(&data).unwrap_or_else(|e| panic!("decode {name}: {e}"));
        assert_eq!(env.v, 1);
        ClientMsg::decode(&env).unwrap_or_else(|e| panic!("client dispatch {name}: {e}"));
    }
    for name in server_fixtures {
        let data = load(name);
        let env = Envelope::decode(&data).unwrap_or_else(|e| panic!("decode {name}: {e}"));
        assert_eq!(env.v, 1);
        ServerEvent::decode(&env).unwrap_or_else(|e| panic!("server dispatch {name}: {e}"));
    }
}

#[test]
fn unknown_type_is_catch_all() {
    let env = Envelope {
        v: 1,
        id: Some("c-1".into()),
        kind: "not_a_message".into(),
        ts: None,
        payload: serde_json::json!({}),
    };
    match ClientMsg::decode(&env) {
        Ok(ClientMsg::Unknown { kind, .. }) => assert_eq!(kind, "not_a_message"),
        other => panic!("expected Unknown, got {other:?}"),
    }
    match ServerEvent::decode(&Envelope {
        v: 1,
        id: None,
        kind: "no_such_event".into(),
        ts: None,
        payload: serde_json::json!({}),
    }) {
        Ok(ServerEvent::Unknown { kind, .. }) => assert_eq!(kind, "no_such_event"),
        other => panic!("expected Unknown, got {other:?}"),
    }
}

#[test]
fn v2_is_unsupported_version() {
    let env = Envelope {
        v: 2,
        id: Some("c-1".into()),
        kind: "auth".into(),
        ts: None,
        payload: serde_json::json!({}),
    };
    let err = ClientMsg::decode(&env).unwrap_err();
    assert_eq!(err.code, "unsupported_version");
    assert!(err.fatal.unwrap_or(false));
    let err = ServerEvent::decode(&env).unwrap_err();
    assert_eq!(err.code, "unsupported_version");
}

#[test]
fn unknown_fields_are_ignored() {
    let mut env: Envelope = Envelope::decode(&load("auth.request.json")).unwrap();
    if let Value::Object(m) = &mut env.payload {
        m.insert("zzz_unknown".into(), Value::String("ignore_me".into()));
    }
    assert!(matches!(
        ClientMsg::decode(&env),
        Ok(ClientMsg::Auth { .. })
    ));
}

#[test]
fn server_event_payloads_round_trip_deterministically() {
    for name in [
        "auth_ok.response.json",
        "board_state_sync.response.json",
        "chat_broadcast.response.json",
        "game_over.response.json",
    ] {
        let env = Envelope::decode(&load(name)).unwrap_or_else(|e| panic!("decode {name}: {e}"));
        // The payload must decode into a typed struct (schema conformance).
        let typed: Value = match env.kind.as_str() {
            "auth_ok" => serde_json::to_value(&{
                let v: termchess::protocol::MatchFound =
                    serde_json::from_value(env.payload.clone()).unwrap();
                v
            })
            .unwrap(),
            "board_state_sync" => serde_json::to_value(&{
                let v: termchess::protocol::BoardStateSync =
                    serde_json::from_value(env.payload.clone()).unwrap();
                v
            })
            .unwrap(),
            "chat_broadcast" => serde_json::to_value(&{
                let v: termchess::protocol::ChatBroadcast =
                    serde_json::from_value(env.payload.clone()).unwrap();
                v
            })
            .unwrap(),
            "game_over" => serde_json::to_value(&{
                let v: termchess::protocol::GameOver =
                    serde_json::from_value(env.payload.clone()).unwrap();
                v
            })
            .unwrap(),
            other => panic!("unexpected kind {other}"),
        };
        // Deterministic: serializing the same struct twice yields identical bytes.
        let first = serde_json::to_vec(&typed).unwrap();
        let second = serde_json::to_vec(&typed).unwrap();
        assert_eq!(first, second, "non-deterministic serialization for {name}");
        // Semantic round-trip: re-parse yields an equal value.
        let reparsed: Value = serde_json::from_slice(&first).unwrap();
        assert_eq!(reparsed, typed, "semantic round-trip failed for {name}");
    }
}

#[test]
fn key_sets_match_wire_names() {
    let payload_keys: &[(&str, &[&str])] = &[
        ("auth.request.json", &["username", "client"]),
        ("make_move.request.json", &["match_id", "from", "to"]),
        (
            "auth_ok.response.json",
            &[
                "match_id",
                "rated",
                "color",
                "you",
                "opponent",
                "time_control",
                "started_at",
            ],
        ),
        (
            "board_state_sync.response.json",
            &[
                "match_id",
                "fen",
                "turn",
                "status",
                "ply",
                "check",
                "last_move",
                "legal_moves",
                "clocks",
                "captured",
                "history",
                "players",
                "can_draw",
            ],
        ),
        (
            "chat_broadcast.response.json",
            &[
                "match_id",
                "from",
                "from_username",
                "text",
                "seq",
                "at",
                "system",
            ],
        ),
        (
            "game_over.response.json",
            &[
                "match_id",
                "result",
                "reason",
                "winner",
                "rating_delta",
                "new_ratings",
                "final_fen",
                "pgn",
                "ended_at",
            ],
        ),
    ];
    for (name, want) in payload_keys {
        let data = load(name);
        let env: Envelope =
            Envelope::decode(&data).unwrap_or_else(|e| panic!("decode {name}: {e}"));
        let json_keys = keys_of(&serde_json::from_slice::<Value>(&data).unwrap());
        let mut expected_env =
            BTreeSet::from(["v".to_string(), "type".to_string(), "payload".to_string()]);
        if env.id.is_some() {
            expected_env.insert("id".to_string());
        }
        if env.ts.is_some() {
            expected_env.insert("ts".to_string());
        }
        assert_eq!(
            json_keys, expected_env,
            "envelope keys for {name} = {json_keys:?}, want {expected_env:?}"
        );
        let payload_keys = keys_of(&env.payload);
        let want: BTreeSet<String> = want.iter().map(|s| s.to_string()).collect();
        assert_eq!(
            payload_keys, want,
            "payload keys for {name} = {payload_keys:?}, want {want:?}"
        );
    }
}
