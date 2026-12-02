# Deployment

termchess chessd is a stateful, long-running WebSocket service deployed as a
single always-on container with a persistent volume. See
[`docs/plans/05-deployment-and-distribution.md`](plans/05-deployment-and-distribution.md)
for the full runbook.

## Container image

Build the distroless image:

```bash
docker build --build-arg VERSION=0.1.0 -t termchess-server:dev .
```

Run locally:

```bash
docker run --rm -d -p 18080:8080 --name tc-smoke \
  -e TERMCHESS_ENV=prod \
  -e TERMCHESS_AUTH_SECRET=dev-secret \
  termchess-server:dev
curl -sf localhost:18080/healthz
```

## Fly.io (primary)

Primary region: `bom` (Mumbai). One machine, one volume at `/data`.

```bash
fly auth login
fly launch --no-deploy --name termchess --region bom
fly volumes create chess_data --region bom --size 1
fly deploy --config deploy/fly/fly.toml
```

## Railway (alternative)

```bash
railway login
railway init --name termchess
railway up
```

Pin `numReplicas: 1` in `deploy/railway/railway.json`.

## Smoke test

Run the deploy smoke suite against a live server:

```bash
make smoke SERVER=https://termchess.fly.dev
# or locally:
make smoke SERVER=http://localhost:18080
```
