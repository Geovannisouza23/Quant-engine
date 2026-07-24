# Architecture

## Where this fits

```
Dashboard  --->  Trading Core (Go)  <--sync gRPC-->  Quant Engine (Rust, this repo)
                       |                                     |
                       | (sole operational authority:        | async, best-effort
                       |  risk, sizing, execution)            v
                       |                              NATS JetStream (events)
                       v
                  Exchange
```

The Trading Core (Go, a separate repository) is the **sole operational
authority**: it alone approves risk, sizes positions, and sends orders
to an exchange. The Quant Engine (this repo) receives market data,
computes indicators/features, detects regime, evaluates strategies, and
proposes a signal with a suggested entry/stop/target. It never executes
anything. This boundary is enforced in code, not just by convention —
see `tests/architecture`.

## Layers

Clean Architecture / light DDD / Ports & Adapters, in one Cargo crate
(not a multi-crate workspace — layering is enforced by
`tests/architecture`'s source-text scan, not by compiler crate
boundaries):

```
interfaces  ->  application  ->  domain
                    ^
                    |
             infrastructure (implements application's output ports)
```

- **`domain`** — pure business logic: candles, indicators, features,
  regime detection, strategies, signals, backtesting, optimization,
  simulation, decisions, datasets. No `tokio`, `tonic`, `prost`,
  `async_nats`, `axum`, `sqlx`, `opentelemetry`, `arrow`, `parquet`, or
  `ort` — ever. A handful of domain types (`Price`, `Quantity`,
  `Timestamp`, a few backtest/decision/optimizer result types) carry a
  narrow, explicitly-documented `Serialize`/`Deserialize` derive purely
  for Postgres JSONB persistence; that is the one exception to "domain
  avoids serde."
- **`application`** — use cases (`usecase/`), input ports (one trait per
  use case, `ports/input/`), output ports (`ports/output/`, implemented
  by `infrastructure`), DTOs (`dto/` — the layer where wire-format
  decimal-as-string strings get parsed into `rust_decimal::Decimal`),
  and mappers between DTOs and domain types. Depends on `domain` and its
  own `ports::output` traits only.
- **`infrastructure`** — concrete adapters: NATS JetStream (event bus +
  consumers), Postgres and in-memory repositories, the ONNX/mock/
  disabled/remote-gRPC model inference providers, the local filesystem
  model registry, Parquet dataset export, object storage, the resource
  scheduler, task executor, clock, identifier generator, and
  observability (logging/metrics/tracing) setup.
- **`interfaces`** — inbound adapters: the gRPC service
  (`QuantEngineService`, all 15 RPCs), HTTP
  (`/health`, `/ready`, `/metrics`), and two NATS consumers.
- **`contracts`** — generated protobuf/gRPC code and the versioned event
  envelope/payloads this service publishes. The only place raw
  `prost`/`tonic` types are named outside `interfaces::grpc` and
  `infrastructure::messaging`.
- **`config`** — all `std::env` access lives here and nowhere else
  (enforced by `tests/architecture`). Layered TOML + environment
  variable overrides via the `config` crate; see `.env.example`.
- **`app`** — the composition root. `providers.rs`/`modules.rs` build
  every concrete adapter and domain module from `Settings`;
  `application.rs` wires them into use cases and the gRPC service;
  `lifecycle.rs` runs the servers and NATS consumers with graceful
  shutdown.

## Processes

Four binaries share the same `app` composition root:

- **`quant-realtime`** — serves gRPC (all 15 RPCs) and HTTP. The only
  binary that serves gRPC, and therefore the only one that currently
  executes anything (see below).
- **`quant-backtest-worker`**, **`quant-feature-worker`**,
  **`quant-optimizer-worker`** — today, all three run the same generic
  worker: HTTP health/ready/metrics plus the two NATS consumers, no gRPC
  surface. See `docs/decisions/0002-in-process-job-execution.md` for why
  they aren't yet specialized per job kind.

A unified `quant-engine` CLI binary (`src/main.rs`) dispatches to the
same `quant_engine::app::{run_realtime, run_worker}` functions via
subcommands, for deployments that prefer one image with a `CMD` override
over four separate binaries.

## Data flow: `EvaluateSignal`

1. Trading Core calls `EvaluateSignal` (candles + optional order book/
   funding/open interest/news context).
2. `interfaces::grpc::mapper` converts the protobuf request into an
   `application::dto::EvaluateSignalRequestDto`.
3. `application::usecase::EvaluateMarketSignalUseCase` builds a
   `CandleSeries` (validates OHLC + series-level invariants), detects
   regime, resolves the requested strategy or strategies (an ensemble is
   synthesized on the fly when more than one is requested), evaluates
   it, and builds a `TradeSignal`.
4. A `TrainingRecord` is persisted (best-effort — a storage hiccup never
   fails the RPC) and a `SignalEvaluated` event is published
   best-effort to NATS.
5. The response is mapped back to protobuf and returned.

Model inference is *not* currently wired into this path — every
`EvaluateSignal` call responds with `inference_mode: DISABLED` and no
`model_prediction`, regardless of what the caller requests. This is a
known, tracked gap (`EvaluateModel` and the model-inference
infrastructure — providers, loader, registry — are fully implemented and
independently tested; only the connection from `EvaluateMarketSignalUseCase`
to `ModelInference` is not yet made).

## Heavy jobs: `RunBacktest` / `RunOptimization` / `ExportDataset`

These RPCs return immediately with a job id and `QUEUED` status. The
actual work runs **in-process**, in a `TaskExecutor::spawn_background`
task, gated by a single shared `ResourceScheduler` semaphore (see
`docs/decisions/0002-in-process-job-execution.md`). Progress and
completion are written to `BacktestRepository`/`OptimizationRepository`
(Postgres if `database.required`, otherwise in-memory) and mirrored as
NATS events. `GetBacktestResult`/`GetOptimizationResult` poll the
repository; `StreamBacktestProgress` does the same over a server-side
stream.

## Known gaps

Tracked, not hidden:

- Model inference is not wired into `EvaluateSignal` (see above).
- `DecisionRepository` (the `TrainingRecord` tree, written by
  `EvaluateSignal` and updated by `RegisterDecisionOutcome`) only has an
  in-memory implementation — outcomes do not survive a process restart
  yet, even though `docs/decisions/0005-postgres-required-for-outcomes.md`
  explains why they should.
- `ObjectStorage` (`infrastructure::storage::local::LocalObjectStorage`)
  is implemented and tested but not wired into any use case.
- 5 of the 7 originally-planned NATS consumers were not built; see
  `docs/decisions/0006-consumer-scope.md`.
- No committed `.onnx` fixture file exists in this repo, so the
  "successful ONNX load and inference" path is exercised by manual
  testing only, not by the automated suite (`tests/model` covers every
  *rejection* path of `ModelLoader` instead).
