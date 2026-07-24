use async_trait::async_trait;
use thiserror::Error;

/// Realtime (`EvaluateSignal`, `CalculateFeatures`'s online path,
/// `AnalyzeMarketRegime`, `ValidateStrategy`, `EvaluateModel`) is
/// deliberately not a variant here — it is always admitted, never
/// scheduled, per the 4-vCPU deployment's stated priority.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum JobKind {
    Backtest,
    FeatureBatch,
    Optimization,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ResourceExhaustedError {
    #[error("admission queue for {kind:?} is full (depth {depth} >= max {max})")]
    QueueFull {
        kind: JobKind,
        depth: usize,
        max: usize,
    },
    #[error("timed out waiting for a {kind:?} slot after {waited_secs}s")]
    AdmissionTimeout { kind: JobKind, waited_secs: u64 },
    #[error("request exceeds the configured candle limit: {requested} > {max}")]
    CandleLimitExceeded { requested: usize, max: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResourceSnapshot {
    pub active_backtests: usize,
    pub active_feature_jobs: usize,
    pub active_optimizations: usize,
    pub task_queue_depth: usize,
}

/// Releases the held slot when dropped — the only way a permit is ever
/// released, so a use case that returns early (including via `?`) can
/// never leak one.
pub trait ResourcePermit: Send {}

/// Admission control for heavy jobs on the 4-vCPU deployment target. A
/// single shared semaphore (see
/// `infrastructure::execution::resource_scheduler`) backs all three
/// `JobKind`s when `heavy_job_mutual_exclusion` is configured `true` —
/// "cap each kind at 1" and "never run two heavy kinds simultaneously"
/// collapse into the same constraint at that point. Realtime paths never
/// call `acquire`.
#[async_trait]
pub trait ResourceScheduler: Send + Sync {
    async fn acquire(
        &self,
        kind: JobKind,
    ) -> Result<Box<dyn ResourcePermit>, ResourceExhaustedError>;
    fn snapshot(&self) -> ResourceSnapshot;
}
