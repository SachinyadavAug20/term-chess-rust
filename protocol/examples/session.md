# Example Session

A complete session from connect to game over:

1. Client opens WebSocket to `wss://termchess.fly.dev/ws`
2. Client sends `auth { username: "alice" }`
3. Server replies `auth_ok { user_id: "u_abc123", username: "alice", rating: 1200 }`
4. Client sends `queue_join { time_control: "600000+0", rated: true }`
5. Server replies `queue_status { position: 1, estimated_wait_ms: 0 }`
6. Server replies `match_found { match_id: "m_xyz789", opponent: {...}, color: "white" }`
7. Server sends `board_state_sync` to both players
8. Client sends `make_move { match_id: "m_xyz789", from: "e2", to: "e4" }`
9. Server sends `board_state_sync` to both players with updated position
10. Play continues until `game_over { result: "white_win", reason: "checkmate" }`
