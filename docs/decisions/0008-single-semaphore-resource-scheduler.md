# 0008 — One shared semaphore backs `Backtest`/`FeatureBatch`/`Optimization` admission

## Status

Accepted.

## Context

The target deployment is a 4-vCPU VM. `RunBacktest`, `RunOptimization`,
and (a still-unimplemented) feature-batch job kind all compete for the
same limited CPU budget, and none of them should be allowed to run
unbounded concurrently with the others — a backtest and an optimization
running at once on a 4-vCPU box would starve both.

## Decision

`infrastructure::execution::SemaphoreResourceScheduler` wraps a single
`tokio::Semaphore`. `config::optimizer::ResourceSchedulerConfig` exposes
per-kind `max_concurrent_*` fields, but when
`heavy_job_mutual_exclusion` is `true` (the default),
`app::providers::build_resource_scheduler` collapses all three into one
semaphore of size 1 — "cap each kind at 1" and "never run two heavy
kinds simultaneously" become the same constraint at that point, so one
semaphore satisfies both. Admission rejects fast (before even trying to
acquire) once `queue_depth_max` callers are already waiting, and bounds
how long any single caller waits via `admission_timeout_secs`.

Realtime RPCs (`EvaluateSignal`, `CalculateFeatures`,
`AnalyzeMarketRegime`, `ValidateStrategy`, `EvaluateModel`) never go
through this scheduler — per the deployment's stated priority, they are
always admitted immediately.

## Consequences

- Setting `heavy_job_mutual_exclusion = false` widens the semaphore to
  `max(max_concurrent_backtests, max_concurrent_feature_jobs,
  max_concurrent_optimizations)` — an approximation, not truly
  independent per-kind limits (the adapter has one semaphore, not three).
  A deployment that genuinely needs independent per-kind concurrency
  limits would need a different adapter, not just a config flag.
- A saturated scheduler surfaces to a caller as `RESOURCE_EXHAUSTED` via
  `interfaces::grpc::error_mapper`, not a hang — `/ready` also reflects
  saturation via `resource_scheduler_saturated` in
  `application::query::HealthQuery`.
