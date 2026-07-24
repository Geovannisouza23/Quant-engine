use crate::domain::prediction::ModelPrediction;
use crate::domain::shared::{DecisionId, SignalId};
use crate::domain::signal::{Confidence, SignalAction};

use super::rejection_reason::RejectionReason;

/// The Quant Engine's record of a candidate decision — proposal only.
/// Deliberately has **no** position-size, leverage, or risk-approval
/// field (checked by `tests/architecture`'s field-name grep, as
/// defense-in-depth alongside the proto's own equivalent absence): those
/// belong exclusively to the Trading Core (Go), after its own Risk
/// Manager approves.
#[derive(Debug, Clone)]
pub struct QuantitativeDecision {
    pub decision_id: DecisionId,
    pub signal_id: SignalId,
    pub action: SignalAction,
    pub raw_confidence: Confidence,
    pub adjusted_confidence: Confidence,
    pub model_prediction: Option<ModelPrediction>,
    pub rejection_reason: Option<RejectionReason>,
}

impl QuantitativeDecision {
    pub fn was_rejected(&self) -> bool {
        self.rejection_reason.is_some()
    }
}
