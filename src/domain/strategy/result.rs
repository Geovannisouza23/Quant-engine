use crate::domain::signal::trade_signal::{EntryPrice, StopPrice, TargetPrice};
use crate::domain::signal::{Confidence, Reason, SignalAction};

/// A strategy's raw evaluation output — not yet a `TradeSignal`. The
/// application layer's Signal Builder (`domain::signal::TradeSignal`'s
/// constructors) turns this into a complete, structurally-valid signal;
/// `StrategyResult` itself may be incomplete for `Hold` (all three prices
/// `None`) but is otherwise exactly the raw material a `TradeSignal`
/// needs.
#[derive(Debug, Clone)]
pub struct StrategyResult {
    pub action: SignalAction,
    pub entry: Option<EntryPrice>,
    pub stop: Option<StopPrice>,
    pub target: Option<TargetPrice>,
    pub confidence: Confidence,
    pub reasons: Vec<Reason>,
    pub indicators_used: Vec<String>,
    pub regime_compatible: bool,
}

impl StrategyResult {
    pub fn hold(confidence: Confidence, reasons: Vec<Reason>) -> Self {
        Self {
            action: SignalAction::Hold,
            entry: None,
            stop: None,
            target: None,
            confidence,
            reasons,
            indicators_used: Vec::new(),
            regime_compatible: true,
        }
    }

    pub fn is_actionable(&self) -> bool {
        matches!(self.action, SignalAction::Buy | SignalAction::Sell)
    }
}
