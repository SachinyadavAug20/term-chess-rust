#!/usr/bin/env bash
# deploy/smoke/smoke.sh — production smoke test for termchess chessd.
#
# Usage:
#   ./deploy/smoke/smoke.sh <SERVER_URL>
#   make smoke SERVER=wss://termchess.fly.dev
#
# Exits non-zero on the first failure; prints a pass/fail summary.
set -euo pipefail

SERVER="${1:-https://termchess.fly.dev}"

# Strip scheme and trailing slash, then build WS URL with /ws path.
HOST="${SERVER#http://}"
HOST="${HOST#https://}"
HOST="${HOST#wss://}"
HOST="${HOST#ws://}"
HOST="${HOST%/}"

if [[ "$SERVER" == https* ]] || [[ "$SERVER" == wss* ]]; then
  WS_SERVER="wss://${HOST}/ws"
else
  WS_SERVER="ws://${HOST}/ws"
fi

FAILURES=0

fail() {
  echo "✗ $1"
  FAILURES=$((FAILURES + 1))
}

pass() {
  echo "✓ $1"
}

echo "▸ health"
if curl -fsS --max-time 5 "$SERVER/healthz" | grep -q '"status":"ok"'; then
  pass "healthz"
else
  fail "healthz"
fi

echo "▸ version"
if curl -fsS "$SERVER/version" | grep -q '"version"'; then
  pass "version"
else
  fail "version"
fi

echo "▸ websocket handshake"
CODE=$(curl -sS --max-time 5 -o /dev/null -w '%{http_code}' \
  -H 'Connection: Upgrade' -H 'Upgrade: websocket' \
  -H 'Sec-WebSocket-Version: 13' -H 'Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==' \
  "$SERVER/ws" 2>/dev/null || true)
if [[ "$CODE" == "101" ]]; then
  pass "websocket handshake (101)"
else
  fail "websocket handshake (got $CODE)"
fi

echo "▸ two-client match (headless)"
if (cd server && go run ./test/e2e/cmd/smokeclient --server "$WS_SERVER" --pairs 1) >/dev/null 2>&1; then
  pass "two-client match"
else
  fail "two-client match"
fi

echo ""
if [[ "$FAILURES" -eq 0 ]]; then
  echo "✓ smoke ok"
  exit 0
else
  echo "✗ smoke failed ($FAILURES check(s) failed)"
  exit 1
fi
