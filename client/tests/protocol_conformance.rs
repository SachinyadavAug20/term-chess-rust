use termchess::protocol::{
    Auth, BoardStateSync, ChatBroadcast, ClientMsg, Envelope, GameOver, MatchFound, ProtocolError,
    QueueJoin, Resign, ServerEvent,
};

/// Round-trip a ClientMsg through Envelope decode/encode.
#[allow(dead_code)]
fn client_msg_round_trip(kind: &str, payload: serde_json::Value) {
    let env = Envelope {
        v: 1,
        id: Some("c-1".into()),
        kind: kind.into(),
        ts: None,
        payload,
    };
    let encoded = env.encode().unwrap();
    let decoded = Envelope::decode(&encoded).unwrap();
    assert_eq!(env.kind, decoded.kind);
    assert_eq!(env.id, decoded.id);
    assert_eq!(env.v, decoded.v);
}

/// Round-trip a ServerEvent through Envelope decode/encode.
#[allow(dead_code)]
fn server_event_round_trip(kind: &str, payload: serde_json::Value) {
    let env = Envelope {
        v: 1,
        id: None,
        kind: kind.into(),
        ts: None,
        payload,
    };
    let encoded = env.encode().unwrap();
    let decoded = Envelope::decode(&encoded).unwrap();
    assert_eq!(env.kind, decoded.kind);
    assert_eq!(env.v, decoded.v);
}

#[test]
fn envelope_version_is_v1() {
    assert_eq!(termchess::protocol::VERSION, 1);
}

#[test]
fn envelope_encodes_decodes() {
    let env = Envelope {
        v: 1,
        id: Some("c-42".into()),
        kind: "auth".into(),
        ts: Some(1234567890),
        payload: serde_json::json!({"username": "alice"}),
    };
    let bytes = env.encode().unwrap();
    let decoded = Envelope::decode(&bytes).unwrap();
    assert_eq!(env, decoded);
}

#[test]
fn unknown_client_kind_catches_all() {
    let env = Envelope {
        v: 1,
        id: Some("c-1".into()),
        kind: "not_a_message".into(),
        ts: None,
        payload: serde_json::json!({}),
    };
    match ClientMsg::decode(&env) {
        Ok(ClientMsg::Unknown { kind, .. }) if kind == "not_a_message" => {}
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
}

#[test]
fn client_msg_decode_auth() {
    let env = Envelope {
        v: 1,
        id: Some("c-1".into()),
        kind: "auth".into(),
        ts: None,
        payload: serde_json::json!({"username": "alice", "password": "s3cr3t", "client": "termchess-tui"}),
    };
    let msg = ClientMsg::decode(&env).unwrap();
    match msg {
        ClientMsg::Auth(auth) => {
            assert_eq!(auth.username, "alice");
            assert_eq!(auth.password.as_deref(), Some("s3cr3t"));
            assert_eq!(auth.client, "termchess-tui");
        }
        other => panic!("expected Auth, got {other:?}"),
    }
}

#[test]
fn client_msg_decode_make_move() {
    let env = Envelope {
        v: 1,
        id: Some("c-2".into()),
        kind: "make_move".into(),
        ts: None,
        payload: serde_json::json!({"match_id": "m_1", "from": "e2", "to": "e4"}),
    };
    let msg = ClientMsg::decode(&env).unwrap();
    match msg {
        ClientMsg::MakeMove(mv) => {
            assert_eq!(mv.match_id, "m_1");
            assert_eq!(mv.from, "e2");
            assert_eq!(mv.to, "e4");
        }
        other => panic!("expected MakeMove, got {other:?}"),
    }
}

#[test]
fn client_msg_decode_resign() {
    let env = Envelope {
        v: 1,
        id: Some("c-3".into()),
        kind: "resign".into(),
        ts: None,
        payload: serde_json::json!({"match_id": "m_xyz789"}),
    };
    let msg = ClientMsg::decode(&env).unwrap();
    match msg {
        ClientMsg::Resign(r) => assert_eq!(r.match_id, "m_xyz789"),
        other => panic!("expected Resign, got {other:?}"),
    }
}

#[test]
fn server_event_decode_auth_ok() {
    let env = Envelope {
        v: 1,
        id: None,
        kind: "auth_ok".into(),
        ts: None,
        payload: serde_json::json!({
            "user": {"user_id": "u_1", "username": "alice", "rating": 1200, "games_played": 0, "wins": 0, "losses": 0, "draws": 0, "is_bot": false, "legend_id": "", "style_tag": ""}
        }),
    };
    let event = ServerEvent::decode(&env).unwrap();
    match event {
        ServerEvent::AuthOk(auth_ok) => {
            assert_eq!(auth_ok.user.username, "alice");
            assert_eq!(auth_ok.user.rating, 1200);
        }
        other => panic!("expected AuthOk, got {other:?}"),
    }
}

#[test]
fn server_event_decode_board_state_sync() {
    let env = Envelope {
        v: 1,
        id: None,
        kind: "board_state_sync".into(),
        ts: None,
        payload: serde_json::json!({
            "match_id": "m_1",
            "fen": "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            "turn": "white",
            "status": "in_progress",
            "ply": 0,
            "check": false,
            "last_move": {"from": "", "to": "", "san": "", "uci": ""},
            "legal_moves": ["e2e4", "d2d4"],
            "captured": {},
            "history": [],
            "players": {"white": {"user_id": "u1", "username": "alice", "rating": 1200, "connected": true}, "black": {"user_id": "u2", "username": "bob", "rating": 1150, "connected": true}},
            "can_draw": false
        }),
    };
    let event = ServerEvent::decode(&env).unwrap();
    match event {
        ServerEvent::BoardStateSync(sync) => {
            assert_eq!(sync.turn, "white");
            assert_eq!(sync.legal_moves.len(), 2);
            assert!(!sync.check);
        }
        other => panic!("expected BoardStateSync, got {other:?}"),
    }
}

#[test]
fn server_event_decode_game_over() {
    let env = Envelope {
        v: 1,
        id: None,
        kind: "game_over".into(),
        ts: None,
        payload: serde_json::json!({
            "match_id": "m_1",
            "result": "white_win",
            "reason": "checkmate",
            "winner": "white",
            "rating_delta": {"white": 25, "black": -25},
            "new_ratings": {"white": 1225, "black": 1175},
            "final_fen": "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            "pgn": "1. e4",
            "ended_at": "2026-01-01T00:00:00Z"
        }),
    };
    let event = ServerEvent::decode(&env).unwrap();
    match event {
        ServerEvent::GameOver(go) => {
            assert_eq!(go.result, "white_win");
            assert_eq!(go.reason, "checkmate");
            assert_eq!(go.winner, "white");
        }
        other => panic!("expected GameOver, got {other:?}"),
    }
}

#[test]
fn auth_struct_parses() {
    let json = r#"{"username":"alice","password":"s3cr3t","client":"termchess-tui"}"#;
    let auth: Auth = serde_json::from_str(json).unwrap();
    assert_eq!(auth.username, "alice");
    assert_eq!(auth.password.as_deref(), Some("s3cr3t"));
    assert_eq!(auth.client, "termchess-tui");
}

#[test]
fn queue_join_struct_parses() {
    let json = r#"{"time_control":{"initial_ms":600000,"increment_ms":0},"rated":true}"#;
    let qj: QueueJoin = serde_json::from_str(json).unwrap();
    assert_eq!(qj.time_control.initial_ms, 600000);
    assert_eq!(qj.time_control.increment_ms, 0);
    assert_eq!(qj.rated, Some(true));
}

#[test]
fn resign_struct_parses() {
    let json = r#"{"match_id":"m_xyz789"}"#;
    let resign: Resign = serde_json::from_str(json).unwrap();
    assert_eq!(resign.match_id, "m_xyz789");
}

#[test]
fn match_found_parses() {
    let json = r#"{
        "match_id": "m_xyz789",
        "rated": true,
        "color": "black",
        "you": {"user_id": "u_abc", "username": "alice", "rating": 1200, "games_played": 5, "wins": 3, "losses": 1, "draws": 1, "is_bot": false, "legend_id": "", "style_tag": ""},
        "opponent": {"user_id": "u_def", "username": "bob", "rating": 1150, "games_played": 5, "wins": 2, "losses": 2, "draws": 1, "is_bot": false, "legend_id": "", "style_tag": ""},
        "time_control": {"initial_ms": 600000, "increment_ms": 0},
        "started_at": "2026-01-01T00:00:00Z"
    }"#;
    let mf: MatchFound = serde_json::from_str(json).unwrap();
    assert_eq!(mf.color, "black");
    assert!(mf.rated);
    assert_eq!(mf.you.username, "alice");
    assert_eq!(mf.opponent.username, "bob");
}

#[test]
fn board_state_sync_parses() {
    let json = r#"{
        "match_id": "m_xyz789",
        "fen": "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        "turn": "white",
        "status": "in_progress",
        "ply": 0,
        "check": false,
        "last_move": {"from": "", "to": "", "san": "", "uci": ""},
        "legal_moves": ["e2e4", "d2d4"],
        "captured": {},
        "history": [],
        "players": {"white": {"user_id": "u1", "username": "alice", "rating": 1200, "connected": true}, "black": {"user_id": "u2", "username": "bob", "rating": 1150, "connected": true}},
        "can_draw": false
    }"#;
    let sync: BoardStateSync = serde_json::from_str(json).unwrap();
    assert_eq!(sync.turn, "white");
    assert_eq!(sync.legal_moves.len(), 2);
    assert!(!sync.check);
}

#[test]
fn chat_broadcast_parses() {
    let json = r#"{
        "match_id": "m_xyz789",
        "from": "u_abc123",
        "from_username": "alice",
        "text": "good game",
        "seq": 1,
        "at": "2026-01-01T00:00:00Z",
        "system": false
    }"#;
    let cb: ChatBroadcast = serde_json::from_str(json).unwrap();
    assert_eq!(cb.text, "good game");
    assert_eq!(cb.seq, 1);
    assert!(!cb.system);
}

#[test]
fn game_over_parses() {
    let json = r#"{
        "match_id": "m_xyz789",
        "result": "white_win",
        "reason": "checkmate",
        "winner": "white",
        "rating_delta": {"white": 25, "black": -25},
        "new_ratings": {"white": 1225, "black": 1175},
        "final_fen": "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        "pgn": "1. e4",
        "ended_at": "2026-01-01T00:00:00Z"
    }"#;
    let go: GameOver = serde_json::from_str(json).unwrap();
    assert_eq!(go.result, "white_win");
    assert_eq!(go.reason, "checkmate");
    assert_eq!(go.winner, "white");
}

#[test]
fn protocol_error_parses() {
    let json = r#"{"code":"illegal_move","message":"king would be left in check","msg_id":"c-1"}"#;
    let err: ProtocolError = serde_json::from_str(json).unwrap();
    assert_eq!(err.code, "illegal_move");
    assert_eq!(err.msg_id.as_deref(), Some("c-1"));
}
