# syntax=docker/dockerfile:1
FROM golang:1.23-bookworm AS builder
WORKDIR /src
RUN --mount=type=cache,target=/root/.cache/go-build \
    --mount=type=cache,target=/go/pkg/mod \
    go mod download
COPY . .
RUN --mount=type=cache,target=/root/.cache/go-build \
    --mount=type=cache,target=/go/pkg/mod \
    CGO_ENABLED=0 go build -trimpath -o /chessd ./server/cmd/chessd

FROM gcr.io/distroless/static-debian12:nonroot
WORKDIR /
COPY --from=builder /chessd /chessd
EXPOSE 8080
ENV TERMCHESS_ADDR=0.0.0.0:8080
ENV TERMCHESS_LOG_LEVEL=info
USER nonroot:nonroot
ENTRYPOINT ["/chessd"]
