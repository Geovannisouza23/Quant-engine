# Event Contracts

This service publishes quantitative events to NATS JetStream; it never
publishes operational events (`OrderSubmitted`, `RiskApproved`,
`BalanceChanged`, ...) — those belong to the Trading Core (Go).

## Envelope

Every event is wrapped in `contracts::events::EventEnvelope<T>`
(`event_id`, `event_type`, `event_version`, `aggregate_id`,
`aggregate_type`, `aggregate_version`, `correlation_id`, `causation_id`,
`idempotency_key`, `occurred_at`, `producer`, `payload`). At the NATS
boundary it's serialized as `EventEnvelope<serde_json::Value>`.

Subject: `{prefix}.{aggregate_type}.{aggregate_id}.events`, where
`prefix` is `config::nats::stream_prefix` (`"quant"` by default) —
`NatsEventBus` threads the configured prefix through
`EventEnvelope::subject_with_prefix`; the stream is provisioned with
`{prefix}.>` as its subject filter, so a custom `stream_prefix` and the
publish subject always stay in sync (see the integration test in
`tests/integration` that caught this needing to be threaded through,
rather than hardcoded).

Ordering is only ever guaranteed per aggregate, not globally, via
`aggregate_version` and the subject naming (JetStream orders messages
within a subject).

Publishing is always best-effort — a failed publish never turns an
otherwise-successful RPC into a failure. Every use case logs and moves
on.

## Payloads (`contracts::events::v1`)

Lifecycle: `QuantEngineStarted`, `QuantEngineReady`, `QuantEngineDegraded`.

Signal: `SignalEvaluated`, `SignalRejected`.

Feature: `FeatureSetCalculated`.

Regime: `MarketRegimeDetected`.

Model/prediction: `ModelPredictionGenerated`, `ShadowPredictionGenerated`,
`ModelPredictionDiverged`, `ApprovedModelReloaded`,
`ApprovedModelReloadFailed`.

Decision/dataset: `DecisionOutcomeRegistered`, `TrainingRecordCreated`,
`DatasetExportRequested`, `DatasetExportStarted`,
`DatasetExportCompleted`, `DatasetExportFailed`.

Backtest: `BacktestRequested`, `BacktestStarted`,
`BacktestProgressUpdated`, `BacktestCompleted`, `BacktestFailed`.

Optimization: `OptimizationRequested`, `OptimizationCompleted`,
`WalkForwardCompleted`.

Strategy: `StrategyValidationCompleted`, `StrategyReloaded`.

Not every payload listed above is currently published by a use case —
some (e.g. `FeatureSetCalculated`, `MarketRegimeDetected`,
`ModelPredictionGenerated`) are defined as part of the contract but not
yet wired to a publish call site. The ones a Go client can actually
expect to receive today are whichever ones the use cases in
`application::usecase` construct and publish — check each use case's
source for its `EventEnvelope::new(...)` calls.

## Inbound (consumed, not published)

Two consumers (`interfaces::consumer`) subscribe to events this crate
proposes as async alternatives to their equivalent synchronous RPCs —
see `docs/decisions/0006-consumer-scope.md` for why only these two exist
and not the other five originally planned:

- `quant.decision.outcome.received` → mirrors `RegisterDecisionOutcome`.
- `quant.model.approved` → mirrors `ReloadApprovedModel`.

Both use the Inbox Pattern (`infrastructure::messaging::nats::consumer::Inbox`)
for consumer-side deduplication on top of JetStream's own redelivery,
extended with an optional Redis-backed claim
(`infrastructure::cache::redis::RedisDedupStore`) so dedup survives a
restart and is shared across the four binaries that all run these
consumers — see `docs/decisions/0009-redis-backed-inbox-extension.md`.

trading-core (Go) now publishes both — see its own
`docs/decisions/0011-real-nats-client-and-redis.md` — which resolves
0006's "proposed contract, no confirmed publisher" caveat for these two
subjects specifically. It also runs its own consumer against
`quant.backtest.*.events`/`quant.optimization.*.events`, forwarding
`BacktestCompleted`/`BacktestFailed`/`OptimizationCompleted` to its
dashboard WebSocket — the reverse direction from the two subjects above,
using the outbound envelope this crate already publishes.
