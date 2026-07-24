# 0002 — Heavy jobs run in-process, gated by a shared semaphore, not on a separate worker

## Status

Accepted (supersedes an earlier plan of dedicated per-job-kind worker
processes consuming `*Requested` NATS events).

## Context

The original design sketch had `quant-realtime` publish
`BacktestRequested`/`OptimizationRequested`/`DatasetExportRequested` and
return immediately, with dedicated `quant-backtest-worker`/
`quant-feature-worker`/`quant-optimizer-worker` processes subscribing to
those events and doing the actual work — a real multi-process job queue.

During implementation, `RunBacktestUseCase`/`RunOptimizationUseCase`/
`ExportDatasetUseCase` were built to do the heavy lifting **themselves**,
in-process, via `TaskExecutor::spawn_background`, gated by a shared
`ResourceScheduler` (a single `tokio::Semaphore`, sized for the 4-vCPU
deployment target). They still publish the `*Requested` event — but
nothing consumes it to trigger execution; it's purely informational.

## Decision

Keep the in-process design. It is simpler, already fully implemented and
tested (see `tests/contract::run_backtest_then_get_backtest_result_reaches_a_terminal_status`,
which runs a real backtest to completion through the gRPC surface), and
the `ResourceScheduler` already provides the concurrency cap a
multi-process queue would exist to provide.

The three worker binaries still exist as separate processes/images
(`quant-backtest-worker`, `quant-feature-worker`, `quant-optimizer-worker`)
because the deployment topology calls for that process boundary — but
today they all run the same generic worker (HTTP health/ready/metrics +
the two NATS consumers, no gRPC), not per-job-kind logic. See
`app::run_worker`'s doc comment.

## Consequences

- **No consumer exists for `BacktestRequested`/`OptimizationRequested`/
  `DatasetExportRequested`** — building one that re-ran the job would
  double-execute it. `interfaces::consumer`'s module doc explains this
  explicitly, so it isn't rediscovered as a "missing feature" later.
- All heavy-job load lands on whichever process is serving
  `quant-realtime`'s gRPC — there is currently no way to horizontally
  scale backtest/optimization throughput across multiple processes. If
  that becomes necessary, the real fix is turning `*Requested` into a
  genuine trigger (moving the `task_executor.run_blocking(...)` call out
  of the use case and into a consumer, with the use case only
  publishing) and retiring the in-process path — not adding a second,
  competing execution path.
