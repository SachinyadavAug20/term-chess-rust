# syntax=docker/dockerfile:1.7
FROM golang:1.23-bookworm AS build
WORKDIR /src
COPY server/go.mod server/go.sum ./
RUN --mount=type=cache,target=/go/pkg/mod go mod download
COPY server/ ./
COPY protocol/ /protocol/
ARG VERSION=dev
ARG COMMIT=none
RUN --mount=type=cache,target=/go/pkg/mod \
    --mount=type=cache,target=/root/.cache/go-build \
    CGO_ENABLED=0 GOOS=linux go build \
      -trimpath -tags netgo,osusergo \
      -ldflags "-s -w -X main.version=${VERSION} -X main.commit=${COMMIT}" \
      -o /out/chessd ./cmd/chessd

FROM gcr.io/distroless/static-debian12:nonroot
COPY --from=build /out/chessd /chessd
USER nonroot:nonroot
EXPOSE 8080
ENV TERMCHESS_ADDR=0.0.0.0:8080 \
    TERMCHESS_DB=/data/chess.db \
    TERMCHESS_LOG_LEVEL=info
VOLUME ["/data"]
HEALTHCHECK --interval=30s --timeout=3s --start-period=5s CMD ["/chessd", "healthcheck"]
ENTRYPOINT ["/chessd"]
