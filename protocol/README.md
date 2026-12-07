# Protocol

Versioned wire contract shared between the Go server and the Rust TUI client.

- `v1.schema.json` — the v1 envelope and message schemas
- `fixtures/*.json` — golden request/response fixtures
- `examples/session.md` — worked example of a full session

## Conventions

- Envelope: `{ "v": 1, "id": "...", "type": "...", "ts": ..., "payload": { } }`
- Transport: WebSocket text frames, UTF-8 JSON
- Subprotocol: `chess.v1`
- Field names: snake_case on the wire, identical across Go and Rust
