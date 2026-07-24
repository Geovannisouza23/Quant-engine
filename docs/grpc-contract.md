# gRPC Contract

Package `quant.v1`, service `QuantEngineService`, defined in
`proto/quant/v1/quant_engine.proto` (+ `proto/quant/v1/model_inference.proto`
for the separate outbound `ModelInferenceService` a `RemoteGrpc`
inference provider calls). Generated code lives at
`contracts::grpc::quant::v1` (`src/contracts/grpc/quant/v1/mod.rs`,
built by `build.rs` via `tonic-prost-build`); nothing outside
`interfaces::grpc` and `infrastructure::messaging` references the
generated types directly (`application::dto` is the transport-agnostic
shape everything else deals in).

This contract **supersedes** trading-core's placeholder proto
(`internal/contracts/grpc/quant/quant_engine.proto`, 2 RPCs, a 3-state
`MarketRegime`) — it is a deliberate redesign, not an additive change,
and is not byte-compatible with it. See
`docs/decisions/0001-proto-redesign.md`.

## RPCs

| RPC | Kind | Notes |
|---|---|---|
| `EvaluateSignal` | unary | The core realtime path. Model inference not yet wired in (see `docs/architecture.md`). |
| `CalculateFeatures` | unary | Returns all 34 `v1` features (see `docs/feature-contracts.md`). |
| `AnalyzeMarketRegime` | unary | One of 10 `MarketRegime` states. |
| `EvaluateModel` | unary | Direct feature-vector-in, prediction-out. Fails with `UNAVAILABLE` when `inference.provider = disabled` or no model is loaded. |
| `RegisterDecisionOutcome` | unary | Idempotent on `decision_id`; fails `NOT_FOUND` if the decision was never created via `EvaluateSignal`. |
| `ValidateStrategy` | unary | Pure, no side effects. |
| `RunBacktest` | unary | Returns a `backtest_id` immediately; runs in-process, gated by the resource scheduler. |
| `GetBacktestResult` | unary | Polls the backtest repository. |
| `StreamBacktestProgress` | server-streaming | Polls the repository every 500ms, closes after one terminal (`COMPLETED`/`FAILED`/`CANCELLED`) update. |
| `RunOptimization` | unary | Same submit/poll pattern as `RunBacktest`. |
| `GetOptimizationResult` | unary | |
| `ExportDataset` | unary | Writes Parquet partitions + `manifest.json`/`_SUCCESS` via `DatasetSink`. |
| `GetFeatureSchema` | unary | The canonical `v1` schema, or a specific version if known. |
| `GetModelMetadata` | unary | Reads the model registry; never writes it. |
| `ReloadApprovedModel` | unary | Validates the registry state/hash for the requested stage; does not itself perform the hot-swap (see `docs/model-inference.md`). |

## Idempotency

RPCs that create a job (`EvaluateSignal`, `CalculateFeatures`,
`AnalyzeMarketRegime`, `EvaluateModel`, `RunBacktest`, `RunOptimization`,
`ExportDataset`) are deduplicated by `request_id` via an in-memory
`moka` cache inside `interfaces::grpc::service::QuantEngineGrpcService`
(TTL/capacity from `config::performance`) — a retried call with the same
`request_id` replays the cached response instead of re-running the use
case. Deduplication is skipped when `request_id` is blank.

`RegisterDecisionOutcome` is the one exception: it is *not* covered by
the moka cache. Its idempotency is keyed on `decision_id` and enforced
durably inside `RegisterDecisionOutcomeUseCase`/its repository, because
outcomes can arrive long after the original decision and must survive a
process restart (once `DecisionRepository` gets a Postgres
implementation — see `docs/architecture.md`'s known gaps).

## Validation

Cheap, transport-level guards run before a request is even parsed
(`interfaces::grpc::validation`): blank required identifiers, candle
payloads over `security.max_candles_per_request`. Deeper validation
(symbol format, decimal parsing, OHLC invariants, ...) happens in
`domain` constructors and `application::mapper`, surfaced as
`INVALID_ARGUMENT`.

## Error mapping

`interfaces::grpc::error_mapper` is the only place an
`ApplicationError` becomes a `tonic::Status`:

| `ApplicationError` | `tonic::Status` code |
|---|---|
| `NotFound`, `Repository(RepositoryError::NotFound)` | `NOT_FOUND` |
| `Validation`, `Domain`, `Mapping`, `Backtest`, `Strategy`, `StrategyRegistry`, `Signal`, `Feature`, `Label`, `RegimeDetection`, `SearchSpace` | `INVALID_ARGUMENT` |
| `IdempotencyConflict` | `ALREADY_EXISTS` |
| `ResourceExhausted` | `RESOURCE_EXHAUSTED` |
| `ModelInference`, `ModelRegistry` | `UNAVAILABLE` |
| `Repository` (other), `EventBus`, `Executor`, `DatasetSink`, `ObjectStorage` | `INTERNAL` |

## Health and reflection

`quant-realtime` serves the standard gRPC health-checking protocol
(`tonic_health`) and server reflection (`tonic_reflection`), so
`grpcurl -plaintext localhost:50051 list` works against a running
instance without a local copy of the `.proto`.
