use async_trait::async_trait;

use crate::domain::backtest::BacktestResult;
use crate::domain::optimizer::OptimizationResult;
use crate::domain::shared::{BacktestId, OptimizationId, Timestamp};

use super::RepositoryError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobStatus {
    Queued,
    Running,
    Completed,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone)]
pub struct BacktestRecord {
    pub backtest_id: BacktestId,
    pub status: JobStatus,
    pub result: Option<BacktestResult>,
    pub error_message: Option<String>,
    pub candles_processed: u64,
    pub total_candles: u64,
    pub trades_so_far: u64,
    pub created_at: Timestamp,
    pub completed_at: Option<Timestamp>,
}

/// Persists backtest jobs across the `RunBacktest` (submit) /
/// `GetBacktestResult` (poll) / `StreamBacktestProgress` (subscribe) RPC
/// split. `quant-realtime` writes the initial `Queued` record and then,
/// via `RunBacktestUseCase`'s `TaskExecutor::spawn_background` job
/// (gated by `ResourceScheduler`), is also the writer of every
/// progress/completion update — there is no separate worker process in
/// the loop for this path today. `infrastructure::repository::{memory,postgres}`
/// implement it.
#[async_trait]
pub trait BacktestRepository: Send + Sync {
    async fn save(&self, record: &BacktestRecord) -> Result<(), RepositoryError>;
    async fn get(&self, id: BacktestId) -> Result<Option<BacktestRecord>, RepositoryError>;
    async fn update_progress(
        &self,
        id: BacktestId,
        candles_processed: u64,
        trades_so_far: u64,
    ) -> Result<(), RepositoryError>;
}

#[derive(Debug, Clone)]
pub struct OptimizationRecord {
    pub optimization_id: OptimizationId,
    pub status: JobStatus,
    pub result: Option<OptimizationResult>,
    pub error_message: Option<String>,
    pub iterations_evaluated: u32,
    pub total_iterations: u32,
    pub created_at: Timestamp,
    pub completed_at: Option<Timestamp>,
}

/// Same submit/poll split as `BacktestRepository`, for
/// `RunOptimization`/`GetOptimizationResult` — kept in the same file
/// since the two record shapes and their lifecycle are structurally
/// identical (the mandatory `ports/output` file list has no dedicated
/// `optimization_repository.rs`).
#[async_trait]
pub trait OptimizationRepository: Send + Sync {
    async fn save(&self, record: &OptimizationRecord) -> Result<(), RepositoryError>;
    async fn get(&self, id: OptimizationId) -> Result<Option<OptimizationRecord>, RepositoryError>;
}
