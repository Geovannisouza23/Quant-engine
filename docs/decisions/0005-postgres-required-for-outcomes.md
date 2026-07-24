# 0005 — Postgres is effectively required once `RegisterDecisionOutcome` is exercised

## Status

Accepted; the Postgres side of this decision is **not yet implemented**
(tracked gap, not hidden — see below).

## Context

`config::database::DatabaseConfig.required` defaults to `false`, and
`quant-realtime` boots and serves most of the RPC surface with zero
external dependencies (see `tests/contract`, which bootstraps the whole
service offline). `BacktestRepository`/`OptimizationRepository` genuinely
work either way (`InMemoryBacktestRepository` or
`PostgresBacktestRepository`, selected by `database.required`).

`DecisionRepository` (the `TrainingRecord` tree — created by
`EvaluateSignal`, updated by `RegisterDecisionOutcome`) is different:
outcomes can arrive minutes to days after the original decision. An
in-memory-only repository means every outcome registered before a
process restart is silently lost — for a table that exists specifically
to support model training data collection, that's a correctness problem,
not just a durability nice-to-have.

## Decision

Treat Postgres as *effectively* required for any deployment that
actually exercises `RegisterDecisionOutcome`/`ExportDataset` in a
meaningful way, even though `database.required = false` lets the
process boot without it. `migrations/0001_init.sql` already defines the
`training_records` table (`record_id`, `decision_id` unique,
`outcome_registered_at`) for this purpose.

## Consequences (current gap)

`infrastructure::repository` has **no Postgres adapter for
`DecisionRepository`** yet — `app::providers::build_decision_repository`
always returns `InMemoryDecisionRepository`, regardless of
`database.required`. This is the most significant known gap in the
current build: implement `PostgresDecisionRepository` against the
existing `training_records` table (mirroring
`PostgresBacktestRepository`'s runtime-checked `sqlx::query`/`query_as`
pattern) and switch `build_decision_repository` to select it the same
way `build_backtest_repositories` already does.
