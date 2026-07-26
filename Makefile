.PHONY: build build-release check fmt fmt-check clippy lint test test-lib test-unit \
	test-integration test-all nextest bench run run-realtime run-worker \
	docker-build docker-up docker-down docker-logs docker-ps \
	migrate audit deny ci clean help

CARGO ?= cargo
BINS := quant-realtime quant-backtest-worker quant-feature-worker quant-optimizer-worker quant-engine

help:
	@echo "make build            - debug build of every binary"
	@echo "make build-release    - release build of every binary"
	@echo "make check            - cargo check (lib + bins)"
	@echo "make fmt              - cargo fmt"
	@echo "make fmt-check        - cargo fmt --check"
	@echo "make clippy           - clippy, all targets, warnings denied"
	@echo "make lint             - fmt-check + clippy"
	@echo "make test             - unit tests (cargo test --lib), the default local loop"
	@echo "make test-unit        - unit + tests/unit (no external services)"
	@echo "make test-integration - tests/integration (needs Docker for testcontainers)"
	@echo "make test-all         - every test target, including integration"
	@echo "make nextest          - cargo nextest run (if cargo-nextest is installed)"
	@echo "make bench            - criterion benchmarks"
	@echo "make run-realtime     - cargo run --bin quant-realtime"
	@echo "make run-worker       - cargo run --bin quant-backtest-worker"
	@echo "make docker-build     - docker compose build"
	@echo "make docker-up        - docker compose up (realtime + workers + NATS + Postgres)"
	@echo "make docker-down      - docker compose down -v"
	@echo "make docker-logs      - docker compose logs -f quant-realtime"
	@echo "make migrate          - run sqlx migrations against DATABASE_URL"
	@echo "make audit            - cargo audit (advisory DB scan)"
	@echo "make deny             - cargo deny check (licenses/advisories/bans)"
	@echo "make ci               - the same checks CI runs, in order"
	@echo "make clean            - cargo clean"

build:
	$(CARGO) build $(addprefix --bin ,$(BINS))

build-release:
	$(CARGO) build --release $(addprefix --bin ,$(BINS))

check:
	$(CARGO) check --lib --bins

fmt:
	$(CARGO) fmt

fmt-check:
	$(CARGO) fmt --check

clippy:
	$(CARGO) clippy --all-targets -- -D warnings

lint: fmt-check clippy

test: test-lib

test-lib:
	$(CARGO) test --lib

# `tests/unit` mirrors/extends the inline `#[cfg(test)]` unit tests with
# no external service dependency — safe to run in any environment.
test-unit:
	$(CARGO) test --test unit --test property --test architecture --test contract --test dataset --test model

# Requires Docker (testcontainers spins up real Postgres/NATS/Redis containers).
test-integration:
	RUN_DOCKER_TESTS=1 $(CARGO) test --lib redis_backed_inbox_dedups_across_independent_instances
	RUN_DOCKER_TESTS=1 $(CARGO) test --test integration --test failure -- --test-threads=1

test-all: test-lib test-unit test-integration

nextest:
	$(CARGO) nextest run

bench:
	$(CARGO) bench

run-realtime:
	$(CARGO) run --bin quant-realtime

run-worker:
	$(CARGO) run --bin quant-backtest-worker

docker-build:
	docker compose build

docker-up:
	docker compose up --build

docker-down:
	docker compose down -v

docker-logs:
	docker compose logs -f quant-realtime

docker-ps:
	docker compose ps

migrate:
	$(CARGO) sqlx migrate run --source migrations

audit:
	$(CARGO) audit

deny:
	$(CARGO) deny check

# Same order as .github/workflows/ci.yml — run this before pushing.
ci: fmt-check clippy test-lib build audit deny
