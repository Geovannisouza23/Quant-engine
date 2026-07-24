use crate::domain::decision::{DecisionContext, DecisionOutcome, QuantitativeDecision};
use crate::domain::market::{Symbol, Timeframe};
use crate::domain::shared::{Timestamp, TrainingRecordId};
use crate::domain::strategy::{StrategyName, StrategyVersion};

use super::outcome_label::OutcomeLabel;

/// One row of a training dataset — the join of a `QuantitativeDecision`,
/// the `DecisionContext` it was made from, whatever `DecisionOutcome`
/// the Trading Core later reported (if any), and the computed
/// `OutcomeLabel` (if the outcome has arrived and enough forward data
/// exists to label it). Assembled by
/// `application::usecase::build_training_records` — this type itself is
/// a plain, dependency-free composition of already-defined domain types,
/// not a duplicate flat copy of their fields.
#[derive(Debug, Clone)]
pub struct TrainingRecord {
    pub record_id: TrainingRecordId,
    pub symbol: Symbol,
    pub timeframe: Timeframe,
    pub strategy_name: StrategyName,
    pub strategy_version: StrategyVersion,
    pub observation_timestamp: Timestamp,
    pub decision: QuantitativeDecision,
    pub decision_context: DecisionContext,
    pub outcome: DecisionOutcome,
    pub label: Option<OutcomeLabel>,
}

impl TrainingRecord {
    pub fn is_labeled(&self) -> bool {
        self.label.is_some()
    }
}
