//! NATS consumers for events this service reacts to but does not itself
//! publish — external inputs, distinct from the quantitative events in
//! `contracts::events::v1` (which this crate only ever publishes, never
//! consumes). Each submodule exposes a `handler` matching
//! `infrastructure::messaging::nats::consumer::run_consumer`'s expected
//! shape; the composition root (`src/app`) is what actually creates the
//! JetStream pull consumer and drives the loop.
//!
//! Both subjects here (`SUBJECT` in each submodule) are contracts this
//! crate *proposes* — mirroring how the `quant.v1` gRPC contract itself
//! supersedes trading-core's placeholder proto (trading-core's ADR 0008
//! grants this side that authority). Neither has a confirmed live
//! publisher today; see `docs/decisions` for the reasoning and the
//! synchronous gRPC RPC each one mirrors
//! (`RegisterDecisionOutcome`/`ReloadApprovedModel`), which remains the
//! primary, load-bearing path.
//!
//! `RunBacktest`/`RunOptimization`/`ExportDataset` deliberately have no
//! matching `*_requested` consumer: the use cases backing those RPCs
//! already execute their work in-process (see the doc comment on
//! `application::ports::output::BacktestRepository`) via
//! `TaskExecutor::spawn_background`, gated by the shared
//! `ResourceScheduler`. A consumer that re-ran them on the
//! `BacktestRequested`/`OptimizationRequested`/`DatasetExportRequested`
//! events they themselves publish would double-execute the same job.

pub mod decision_outcome_received;
pub mod model_approved;
