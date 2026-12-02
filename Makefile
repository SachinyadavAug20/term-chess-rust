SHELL := /bin/bash

VERSION ?= $(shell git describe --tags --always --dirty 2>/dev/null || echo dev)
COMMIT  ?= $(shell git rev-parse --short HEAD 2>/dev/null || echo none)
SERVER_BIN := bin/chessd
CLIENT_BIN := client/target/release/termchess
LDFLAGS := -s -w -X main.version=$(VERSION) -X main.commit=$(COMMIT)
SERVER ?= http://127.0.0.1:8080

.PHONY: help fmt lint test build ci e2e dev smoke release play plans-sync clean

help: ## show available targets
	@awk 'BEGIN {FS = ":.*##"} /^[a-zA-Z_-]+:.*##/ {printf "  \033[36m%-12s\033[0m %s\n", $$1, $$2}' $(MAKEFILE_LIST)

fmt: ## format Go and Rust sources
	cd server && gofmt -w .
	cd client && cargo fmt

lint: ## vet, golangci-lint (if installed), rustfmt check, clippy
	cd server && go vet ./...
	@if command -v golangci-lint >/dev/null 2>&1; then \
		cd server && golangci-lint run ./...; \
	else \
		echo "golangci-lint not installed; skipping (CI installs it)"; \
	fi
	cd client && cargo fmt --check
	cd client && cargo clippy --all-targets -- -D warnings

test: ## run Go tests with -race and Rust tests
	cd server && go test -race ./...
	cd client && cargo test

build: ## build bin/chessd and the termchess client
	mkdir -p bin
	cd server && go build -trimpath -ldflags "$(LDFLAGS)" -o ../$(SERVER_BIN) ./cmd/chessd
	cd client && cargo build --release
	@echo "built $(SERVER_BIN) and $(CLIENT_BIN)"

ci: fmt lint test build ## what CI runs: fmt + lint + test + build

e2e: ## run the end-to-end integration suite
	@if [ -d server/test/e2e ]; then \
		cd server && go test -race -count=1 ./test/e2e/...; \
	else \
		echo "no e2e suite yet (arrives in TICKET-15)"; \
	fi

dev: build ## build then run the server in the foreground
	./$(SERVER_BIN) --addr 127.0.0.1:8080

smoke: ## run the deploy smoke suite against $(SERVER)
	@if [ -f deploy/smoke/smoke.sh ]; then \
		bash deploy/smoke/smoke.sh $(SERVER); \
	else \
		echo "no smoke suite yet (arrives in TICKET-17)"; \
	fi

play: build ## build and run a local server + client for manual play
	./$(SERVER_BIN) --addr 127.0.0.1:8080 & \
	SERVER_PID=$$!; \
	sleep 1; \
	./$(CLIENT_BIN) --server ws://127.0.0.1:8080/ws --username "$${USER:-guest}"; \
	kill $$SERVER_PID 2>/dev/null || true

release: ## cut a release via cargo-dist (see docs/release.md)
	@echo "release: git tag vX.Y.Z && git push origin vX.Y.Z"

plans-sync: ## mirror ../plans into docs/plans and commit
	mkdir -p docs/plans
	cp ../plans/*.md docs/plans/
	git add docs/plans
	git commit -m "docs(plans): sync design docs at $$(date +%Y-%m-%d)" || true

clean: ## remove build artifacts
	rm -rf bin client/target
