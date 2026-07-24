use std::collections::HashMap;
use std::sync::Mutex;

use async_trait::async_trait;

use crate::application::ports::output::{
    BacktestRecord, BacktestRepository, OptimizationRecord, OptimizationRepository, RepositoryError,
};
use crate::domain::shared::{BacktestId, OptimizationId};

/// In-memory `BacktestRepository`/`OptimizationRepository` — the default
/// for `test`/`development` profiles and for any deployment that hasn't
/// wired Postgres. Data does not survive a process restart (acceptable
/// for backtest/optimization jobs, which are naturally re-runnable,
/// unlike decision outcomes — see `docs/decisions` on why
/// `DecisionRepository` doesn't get the same in-memory-is-fine
/// treatment for production).
#[derive(Default)]
pub struct InMemoryBacktestRepository {
    backtests: Mutex<HashMap<BacktestId, BacktestRecord>>,
    optimizations: Mutex<HashMap<OptimizationId, OptimizationRecord>>,
}

impl InMemoryBacktestRepository {
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl BacktestRepository for InMemoryBacktestRepository {
    async fn save(&self, record: &BacktestRecord) -> Result<(), RepositoryError> {
        let mut guard = self
            .backtests
            .lock()
            .map_err(|_| RepositoryError::OperationFailed("poisoned lock".to_string()))?;
        guard.insert(record.backtest_id, record.clone());
        Ok(())
    }

    async fn get(&self, id: BacktestId) -> Result<Option<BacktestRecord>, RepositoryError> {
        let guard = self
            .backtests
            .lock()
            .map_err(|_| RepositoryError::OperationFailed("poisoned lock".to_string()))?;
        Ok(guard.get(&id).cloned())
    }

    async fn update_progress(
        &self,
        id: BacktestId,
        candles_processed: u64,
        trades_so_far: u64,
    ) -> Result<(), RepositoryError> {
        let mut guard = self
            .backtests
            .lock()
            .map_err(|_| RepositoryError::OperationFailed("poisoned lock".to_string()))?;
        if let Some(record) = guard.get_mut(&id) {
            record.candles_processed = candles_processed;
            record.trades_so_far = trades_so_far;
        }
        Ok(())
    }
}

#[async_trait]
impl OptimizationRepository for InMemoryBacktestRepository {
    async fn save(&self, record: &OptimizationRecord) -> Result<(), RepositoryError> {
        let mut guard = self
            .optimizations
            .lock()
            .map_err(|_| RepositoryError::OperationFailed("poisoned lock".to_string()))?;
        guard.insert(record.optimization_id, record.clone());
        Ok(())
    }

    async fn get(&self, id: OptimizationId) -> Result<Option<OptimizationRecord>, RepositoryError> {
        let guard = self
            .optimizations
            .lock()
            .map_err(|_| RepositoryError::OperationFailed("poisoned lock".to_string()))?;
        Ok(guard.get(&id).cloned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::ports::output::JobStatus;
    use crate::domain::shared::{Id, Timestamp};

    #[tokio::test]
    async fn save_then_get_round_trips() {
        let repo = InMemoryBacktestRepository::new();
        let id: BacktestId = Id::generate();
        let record = BacktestRecord {
            backtest_id: id,
            status: JobStatus::Queued,
            result: None,
            error_message: None,
            candles_processed: 0,
            total_candles: 100,
            trades_so_far: 0,
            created_at: Timestamp::now(),
            completed_at: None,
        };
        BacktestRepository::save(&repo, &record).await.unwrap();
        let fetched = BacktestRepository::get(&repo, id).await.unwrap().unwrap();
        assert_eq!(fetched.total_candles, 100);
    }

    #[tokio::test]
    async fn update_progress_mutates_the_stored_record() {
        let repo = InMemoryBacktestRepository::new();
        let id: BacktestId = Id::generate();
        let record = BacktestRecord {
            backtest_id: id,
            status: JobStatus::Running,
            result: None,
            error_message: None,
            candles_processed: 0,
            total_candles: 100,
            trades_so_far: 0,
            created_at: Timestamp::now(),
            completed_at: None,
        };
        BacktestRepository::save(&repo, &record).await.unwrap();
        repo.update_progress(id, 50, 3).await.unwrap();
        let fetched = BacktestRepository::get(&repo, id).await.unwrap().unwrap();
        assert_eq!(fetched.candles_processed, 50);
        assert_eq!(fetched.trades_so_far, 3);
    }
}
