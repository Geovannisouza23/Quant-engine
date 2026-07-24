# 0006 — Only 2 of the originally-planned 7 NATS consumers were built

## Status

Accepted.

## Context

The original plan called for 7 consumers: `backtest_requested`,
`optimization_requested`, `dataset_export_requested`,
`market_event_received`, `decision_outcome_received`, `model_approved`,
`strategy_reload_requested`. Building each one honestly (not as a
no-op/fake handler) required checking whether it had real backing logic
to call and a real reason to exist.

## Decision, per consumer

- **`backtest_requested`, `optimization_requested`,
  `dataset_export_requested`** — not built. The use cases behind
  `RunBacktest`/`RunOptimization`/`ExportDataset` already execute their
  work in-process (see `docs/decisions/0002-in-process-job-execution.md`).
  A consumer that re-ran them on the very `*Requested` event they
  publish would double-execute the same job — actively wrong, not just
  redundant.
- **`market_event_received`** — not built. Checked trading-core's actual
  `MarketEvent` handling (`internal/domain/event`,
  `internal/interfaces/consumer/event`): it's news/event-assessment data
  fed by an internal scheduled poller, not published to NATS by
  trading-core at all. There is no real publisher for this crate to
  subscribe to. The equivalent input already exists synchronously as
  `NewsContext` on `EvaluateSignalRequest`/`CalculateFeaturesRequest`.
- **`strategy_reload_requested`** — not built. `StrategyRegistry` is
  constructed once at startup from compiled-in strategy implementations
  (`app::modules::build_strategy_registry`); there is no dynamic/
  external strategy-loading mechanism for a "reload" to act on. Building
  a consumer that received this event and did nothing meaningful would
  be a fake handler.
- **`decision_outcome_received`, `model_approved`** — built, real. Each
  is a thin async alternative to an existing, fully-functional
  synchronous RPC (`RegisterDecisionOutcome`, `ReloadApprovedModel`
  respectively), calling the exact same `application::ports::input` port
  the RPC does, through the same Inbox Pattern dedup as every other NATS
  consumer in this crate.

## Consequences

- Both built consumers' subjects (`quant.decision.outcome.received`,
  `quant.model.approved`) are **proposed** contracts, in the same sense
  the `quant.v1` proto itself is (see
  `docs/decisions/0001-proto-redesign.md`) — no publisher for either is
  confirmed to exist yet on the trading-core side or elsewhere. The
  synchronous RPCs they mirror remain the primary, load-bearing path.
- If a genuine out-of-process job queue is ever built (see 0002's
  consequences), `backtest_requested`/`optimization_requested`/
  `dataset_export_requested` would need to be revisited together with
  removing the in-process execution path — not added alongside it.
