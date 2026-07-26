# Quant Engine

Quantitative processing engine for the Aegis trading system.

## Purpose

`quant-engine` receives market data, computes indicators and features, detects market regime, evaluates strategies, runs backtests/optimizations, exports datasets, and serves model-inference-related contracts.

It never sends orders, sizes positions, approves risk, or stores broker credentials. Trading authority stays in the Go `trading-core`.

## Quick Start

```bash
cp .env.example .env
make check
make test
make run-realtime
```

With Docker:

```bash
make docker-up
```

This brings up `nats`, `redis`, and `postgres` alongside `quant-realtime`
and the three workers, all on `aegis-net` — an **external** Docker
network shared with `trading-core`'s own `docker-compose.yml`, so its
`api`/`worker` containers can reach this stack's NATS/Redis by service
name. One-time setup before bringing up either repo's stack:

```bash
docker network create aegis-net
```

This compose file requires its own `nats`/`postgres` (`QUANT_ENGINE__NATS__REQUIRED`/
`QUANT_ENGINE__DATABASE__REQUIRED` are `"true"` here, though `false` is
the code default for standalone/local runs) but `redis` stays optional
(`QUANT_ENGINE__REDIS__REQUIRED: "false"`) — an unreachable Redis just
falls back to the in-process `moka`-only Inbox dedup. See
[ADR 0009](docs/decisions/0009-redis-backed-inbox-extension.md).

## Main Commands

```bash
make fmt-check
make clippy
make test-unit
make test-integration
make build-release
make ci
```

## Structure

- `src/domain` - pure quantitative domain logic.
- `src/application` - use cases, DTOs, ports, mappers, commands, queries.
- `src/infrastructure` - NATS, Postgres, model inference, storage, datasets, observability.
- `src/interfaces` - gRPC, HTTP health/metrics, NATS consumers.
- `src/contracts` - generated protobuf and event contracts.
- `src/app` - composition root and lifecycle.
- `proto` - gRPC contract source.
- `docs` - architecture, contracts, ADRs, feature/model/backtest documentation.
- `tests` - architecture, contract, dataset, failure, integration, model, property, unit suites.

## Release

Current initial release: `v0.1.0`.
