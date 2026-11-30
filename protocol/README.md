# termchess wire protocol

Versioned, frame-based WebSocket protocol shared by the Go server and the Rust
client. The contract lives in this directory: the JSON Schema (`v1.schema.json`),
golden fixtures (`fixtures/*.json`), and an annotated happy-path transcript
(`examples/session.md`). Bindings exist in `server/internal/protocol` (Go) and
`client/src/protocol` (Rust).

## Envelope

Every frame is exactly:

```json
{ "v": 1, "id": "c-000017", "type": "make_move", "ts": 1764500000123, "payload": { } }
```

| Field | Required | Meaning |
|-------|----------|---------|
| `v` | yes | Protocol major version. The server rejects `v != 1` with `error{code:"unsupported_version"}`. |
| `id` | client→server | Client-correlated request id (`^[A-Za-z0-9_-]{1,64}$`). Echoed in `error.msg_id`. |
| `type` | yes | Snake-case discriminator. |
| `ts` | no | Client monotonic-ish millis; logged only. |
| `payload` | yes (may be `{}`) | Type-specific body. |

Server frames reuse the same envelope; `id` is absent unless echoing a client id.

## Versioning

`v` is the major version. Minor additions (new optional payload fields, new event
types) do not bump it; clients ignore unknown fields and unknown `type` values.
Removing or renaming a field, or changing a semantic, requires `v: 2` and a
dual-stack rollout window.

Golden fixtures in `fixtures/` are asserted by both language test suites and must
round-trip byte-stable under re-encode.
