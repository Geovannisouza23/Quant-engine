use std::sync::Arc;

use tracing::warn;

use crate::application::ports::output::{CandleHistory, DecisionRepository, RepositoryError};
use crate::domain::dataset::{LabelVersion, TrainingRecord};
use crate::domain::services::{LabelContext, RegimeDetector, calculate_label};
use crate::domain::shared::Timestamp;
use crate::domain::signal::{ActionableSide, SignalAction};

/// Outcome of one `run_once()` poll. Logged, not surfaced to any
/// caller — this job has none, it just ticks on a timer
/// (`app::lifecycle`).
#[derive(Debug, Default, Clone, Copy)]
pub struct LabelRunSummary {
    pub candidates: usize,
    pub labeled: usize,
    pub skipped_not_ready: usize,
    pub errors: usize,
}

/// Computes `OutcomeLabel`s for `TrainingRecord`s once their
/// forward-looking horizon has enough candle history behind it — the
/// missing piece that makes this crate's Parquet exports actually
/// trainable (`domain::services::label_calculator` was implemented and
/// tested but never called from production code before this). Runs as
/// a background poll, not a request handler: readiness is a data-
/// coverage question against `CandleHistory`, never `Clock::now()` —
/// see `try_label`.
pub struct LabelPendingDecisionsUseCase {
    decisions: Arc<dyn DecisionRepository>,
    candle_history: Arc<dyn CandleHistory>,
    regime_detector: Arc<dyn RegimeDetector>,
    label_version: LabelVersion,
    horizon_candles: usize,
    batch_size: usize,
}

impl LabelPendingDecisionsUseCase {
    pub fn new(
        decisions: Arc<dyn DecisionRepository>,
        candle_history: Arc<dyn CandleHistory>,
        regime_detector: Arc<dyn RegimeDetector>,
        label_version: LabelVersion,
        horizon_candles: usize,
        batch_size: usize,
    ) -> Self {
        Self {
            decisions,
            candle_history,
            regime_detector,
            label_version,
            horizon_candles,
            batch_size,
        }
    }

    /// One poll: fetch pending records, label whichever ones already
    /// have enough forward data, leave the rest pending for the next
    /// call. A single record's failure is logged and counted, never
    /// propagated — one bad record must never stop the batch.
    pub async fn run_once(&self) -> LabelRunSummary {
        let pending = match self.decisions.find_pending_labels(self.batch_size).await {
            Ok(records) => records,
            Err(err) => {
                warn!(error = %err, "label_pending_decisions: failed to fetch pending records");
                return LabelRunSummary::default();
            }
        };
        let mut summary = LabelRunSummary {
            candidates: pending.len(),
            ..Default::default()
        };
        for record in &pending {
            match self.try_label(record).await {
                Ok(true) => summary.labeled += 1,
                Ok(false) => summary.skipped_not_ready += 1,
                Err(err) => {
                    warn!(
                        error = %err,
                        record_id = %record.record_id,
                        "label_pending_decisions: failed to label record"
                    );
                    summary.errors += 1;
                }
            }
        }
        summary
    }

    /// `Ok(true)` — labeled. `Ok(false)` — not enough forward data yet,
    /// still pending. `Err(_)` — the repository write itself failed
    /// (e.g. record deleted concurrently); counted as an error, not a
    /// panic.
    async fn try_label(&self, record: &TrainingRecord) -> Result<bool, RepositoryError> {
        let tf_duration = record.timeframe.duration();
        let feature_cutoff = record.observation_timestamp;
        // One candle after the decision — the minimal gap that
        // satisfies `calculate_label`'s `feature_cutoff <
        // label_horizon_start` invariant, matching the convention its
        // own tests use (cutoff = candle N, horizon_start = candle N+1).
        let label_horizon_start = Timestamp::new(feature_cutoff.value() + tf_duration);
        let horizon_end =
            Timestamp::new(label_horizon_start.value() + tf_duration * self.horizon_candles as i32);

        // Buffered on both ends: one timeframe back so a candle at or
        // before `feature_cutoff` is findable (calculate_label's own
        // `cutoff_close` lookup), one forward so the horizon-end candle
        // itself is included under the `< end` half-open range.
        let range_start = Timestamp::new(feature_cutoff.value() - tf_duration);
        let range_end = Timestamp::new(horizon_end.value() + tf_duration);
        let candles = self
            .candle_history
            .range(&record.symbol, record.timeframe, range_start, range_end)
            .await;

        // The readiness check: data coverage, not wall-clock time. This
        // is what keeps a record from being permanently stamped with an
        // empty label the first time it's polled, long before its
        // horizon exists — `calculate_label` itself would happily
        // return an all-`None` label for "too early", and `apply_label`
        // has no re-labeling path, so that check must happen here,
        // before calling it.
        if !candles
            .iter()
            .any(|c| c.close_time().value() >= horizon_end.value())
        {
            return Ok(false);
        }

        let (entry_price, stop_price, target_price) = match &record.decision.proposed_levels {
            Some(levels) => (
                Some(levels.entry.value()),
                Some(levels.stop.value()),
                Some(levels.target.value()),
            ),
            None => (None, None, None),
        };
        let side = match record.decision.action {
            SignalAction::Buy => Some(ActionableSide::Buy),
            SignalAction::Sell => Some(ActionableSide::Sell),
            SignalAction::Hold => None,
        };

        let ctx = LabelContext {
            candles: &candles,
            feature_cutoff,
            label_horizon_start,
            label_horizon_candles: self.horizon_candles,
            entry_price,
            stop_price,
            target_price,
            side,
            regime_detector: Some(self.regime_detector.as_ref()),
        };

        match calculate_label(&ctx, self.label_version.clone()) {
            Ok(label) => {
                self.decisions.apply_label(record.record_id, label).await?;
                Ok(true)
            }
            Err(err) => {
                // Unreachable by construction — label_horizon_start is
                // always feature_cutoff + one timeframe above, so
                // calculate_label's own cutoff-before-horizon guard
                // never trips. Treated as "not ready" rather than
                // panicking if it ever somehow does.
                warn!(error = %err, "label_pending_decisions: unreachable cutoff/horizon ordering violation");
                Ok(false)
            }
        }
    }
}
