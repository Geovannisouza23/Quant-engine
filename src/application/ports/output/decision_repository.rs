use async_trait::async_trait;

use crate::domain::dataset::{OutcomeLabel, TrainingRecord};
use crate::domain::decision::DecisionOutcome;
use crate::domain::shared::{DecisionId, TrainingRecordId};

use super::RepositoryError;

/// Persists `TrainingRecord`s — created at decision time (with
/// `outcome = DecisionOutcome::not_executed()` and `label = None`) and
/// updated later as `RegisterDecisionOutcome` and label computation
/// arrive. `infrastructure::repository::postgres` is the only realistic
/// implementation for production use (see docs/decisions — outcomes can
/// arrive minutes to days later and must survive a process restart);
/// `infrastructure::repository::memory` exists for tests and the
/// no-Postgres local dev profile.
#[async_trait]
pub trait DecisionRepository: Send + Sync {
    async fn save(&self, record: &TrainingRecord) -> Result<(), RepositoryError>;
    async fn get(&self, id: TrainingRecordId) -> Result<Option<TrainingRecord>, RepositoryError>;
    async fn find_by_decision_id(
        &self,
        decision_id: DecisionId,
    ) -> Result<Option<TrainingRecord>, RepositoryError>;

    /// Idempotent: applies `outcome` only if none has been registered
    /// yet for `decision_id` (guarded by the record's own
    /// `outcome.order_created`/timestamps state, not a separate
    /// idempotency-key table — `decision_id` is already the natural
    /// business key). Returns `true` iff this call is the one that
    /// applied it; `false` means a prior call (or redelivery) already
    /// did, and the caller should treat the request as already
    /// satisfied, not as an error.
    async fn apply_outcome(
        &self,
        decision_id: DecisionId,
        outcome: DecisionOutcome,
    ) -> Result<bool, RepositoryError>;

    async fn apply_label(
        &self,
        record_id: TrainingRecordId,
        label: OutcomeLabel,
    ) -> Result<(), RepositoryError>;

    /// Training records observed within `[start, end)`, for
    /// `ExportDataset` — bounded by the caller's requested period, never
    /// an unbounded full-table scan.
    async fn find_in_range(
        &self,
        symbol: &crate::domain::market::Symbol,
        timeframe: crate::domain::market::Timeframe,
        start: crate::domain::shared::Timestamp,
        end: crate::domain::shared::Timestamp,
    ) -> Result<Vec<TrainingRecord>, RepositoryError>;

    /// Every `TrainingRecord` not yet labeled (`label.is_none()`),
    /// oldest `observation_timestamp` first, capped at `limit`. For
    /// `application::usecase::label_pending_decisions`. "Pending" means
    /// only "not yet labeled" — whether enough forward candle data
    /// actually exists to label it is that use case's concern (via
    /// `CandleHistory`), not this repository's: a time-based filter
    /// here would either duplicate horizon math this layer shouldn't
    /// own, or risk excluding a record that's actually ready. `limit`
    /// keeps one poll from scanning an unbounded backlog — a backlog
    /// larger than `limit` still makes steady progress across polls,
    /// since labeled records naturally drop out of this set.
    async fn find_pending_labels(
        &self,
        limit: usize,
    ) -> Result<Vec<TrainingRecord>, RepositoryError>;
}
