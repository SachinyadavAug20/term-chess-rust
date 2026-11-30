# Annotated happy-path session

```text
C->S: {"v":1,"id":"c-1","type":"auth","payload":{"username":"sachin","client":"termchess/0.1.0"}}
S->C: {"v":1,"type":"auth_ok","payload":{"match_id":"m_01J8Z3QF","rated":true,"color":"white",...}}

C->S: {"v":1,"id":"c-2","type":"queue_join","payload":{"time_control":{"initial_ms":600000,"increment_ms":0}}}
S->C: {"v":1,"type":"queue_status","payload":{"position":1,"queued":4,...}}

S->C: {"v":1,"type":"match_found","payload":{"match_id":"m_01J8Z3QF","rated":true,"color":"white",...}}

C->S: {"v":1,"id":"c-5","type":"make_move","payload":{"match_id":"m_01J8Z3","from":"e2","to":"e4"}}
S->C: {"v":1,"type":"board_state_sync","payload":{"match_id":"m_01J8Z3QF","fen":"...","turn":"black",...}}

C->S: {"v":1,"id":"c-6","type":"send_chat","payload":{"match_id":"m_01J8Z3","text":"gl hf"}}
S->C: {"v":1,"type":"chat_broadcast","payload":{"match_id":"m_01J8Z3QF","from":"u_8f21","text":"gl hf",...}}

S->C: {"v":1,"type":"game_over","payload":{"match_id":"m_01J8Z3QF","result":"white_win","reason":"checkmate",...}}
```

See `fixtures/*.json` for the machine-asserted golden copies of `auth`,
`make_move`, `auth_ok`, `board_state_sync`, `chat_broadcast`, and `game_over`.
