use std::collections::HashMap;
use std::sync::Mutex;

use async_trait::async_trait;

use crate::application::ports::output::{DecisionRepository, RepositoryError};
use crate::domain::dataset::{OutcomeLabel, TrainingRecord};
use crate::domain::decision::DecisionOutcome;
use crate::domain::market::{Symbol, Timeframe};
use crate::domain::shared::{DecisionId, Timestamp, TrainingRecordId};

/// In-memory `DecisionRepository` — for tests and the no-Postgres local
/// dev profile only. Production deployments that exercise
/// `RegisterDecisionOutcome` must use
/// `infrastructure::repository::postgres` (see docs/decisions): outcomes
/// arrive asynchronously, sometimes days later, and must survive a
/// process restart, which this adapter cannot provide.
#[derive(Default)]
pub struct InMemoryDecisionRepository {
    by_record_id: Mutex<HashMap<TrainingRecordId, TrainingRecord>>,
}

impl InMemoryDecisionRepository {
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl DecisionRepository for InMemoryDecisionRepository {
    async fn save(&self, record: &TrainingRecord) -> Result<(), RepositoryError> {
        let mut guard = self
            .by_record_id
            .lock()
            .map_err(|_| RepositoryError::OperationFailed("poisoned lock".to_string()))?;
        guard.insert(record.record_id, record.clone());
        Ok(())
    }

    async fn get(&self, id: TrainingRecordId) -> Result<Option<TrainingRecord>, RepositoryError> {
        let guard = self
            .by_record_id
            .lock()
            .map_err(|_| RepositoryError::OperationFailed("poisoned lock".to_string()))?;
        Ok(guard.get(&id).cloned())
    }

    async fn find_by_decision_id(
        &self,
        decision_id: DecisionId,
    ) -> Result<Option<TrainingRecord>, RepositoryError> {
        let guard = self
            .by_record_id
            .lock()
            .map_err(|_| RepositoryError::OperationFailed("poisoned lock".to_string()))?;
        Ok(guard
            .values()
            .find(|r| r.decision.decision_id == decision_id)
            .cloned())
    }

    async fn apply_outcome(
        &self,
        decision_id: DecisionId,
        outcome: DecisionOutcome,
    ) -> Result<bool, RepositoryError> {
        let mut guard = self
            .by_record_id
            .lock()
            .map_err(|_| RepositoryError::OperationFailed("poisoned lock".to_string()))?;
        let Some(record) = guard
            .values_mut()
            .find(|r| r.decision.decision_id == decision_id)
        else {
            return Err(RepositoryError::NotFound);
        };
        // Idempotency guard: an outcome is only ever applied once — a
        // record whose outcome already has an `exited_at` (or was
        // explicitly marked not-executed with `order_created == false`
        // already recorded) is left untouched on a redelivered call.
        let already_applied = record.outcome.order_created || record.outcome.exited_at.is_some();
        if already_applied {
            return Ok(false);
        }
        record.outcome = outcome;
        Ok(true)
    }

    async fn apply_label(
        &self,
        record_id: TrainingRecordId,
        label: OutcomeLabel,
    ) -> Result<(), RepositoryError> {
        let mut guard = self
            .by_record_id
            .lock()
            .map_err(|_| RepositoryError::OperationFailed("poisoned lock".to_string()))?;
        let record = guard.get_mut(&record_id).ok_or(RepositoryError::NotFound)?;
        record.label = Some(label);
        Ok(())
    }

    async fn find_in_range(
        &self,
        symbol: &Symbol,
        timeframe: Timeframe,
        start: Timestamp,
        end: Timestamp,
    ) -> Result<Vec<TrainingRecord>, RepositoryError> {
        let guard = self
            .by_record_id
            .lock()
            .map_err(|_| RepositoryError::OperationFailed("poisoned lock".to_string()))?;
        Ok(guard
            .values()
            .filter(|r| {
                &r.symbol == symbol
                    && r.timeframe == timeframe
                    && r.observation_timestamp.value() >= start.value()
                    && r.observation_timestamp.value() < end.value()
            })
            .cloned()
            .collect())
    }

    async fn find_pending_labels(
        &self,
        limit: usize,
    ) -> Result<Vec<TrainingRecord>, RepositoryError> {
        let guard = self
            .by_record_id
            .lock()
            .map_err(|_| RepositoryError::OperationFailed("poisoned lock".to_string()))?;
        let mut pending: Vec<TrainingRecord> = guard
            .values()
            .filter(|r| r.label.is_none())
            .cloned()
            .collect();
        pending.sort_by_key(|r| r.observation_timestamp.value());
        pending.truncate(limit);
        Ok(pending)
    }
}
