use std::fmt;

use serde::{Deserialize, Serialize};

/// The three-way candidate action a signal proposes. Never a command:
/// the Trading Core (Go) may accept, reject, resize, or ignore it.
/// `Serialize`/`Deserialize` derived for the Postgres-JSONB-persistence
/// reason documented on `domain::shared::Price`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SignalAction {
    Buy,
    Sell,
    Hold,
}

impl fmt::Display for SignalAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::Buy => "BUY",
            Self::Sell => "SELL",
            Self::Hold => "HOLD",
        };
        write!(f, "{s}")
    }
}

/// A strict 2-variant subset of `SignalAction`, structurally distinct
/// from it. `TradeSignal::actionable` only accepts an `ActionableSide` —
/// making it a compile error to construct a "priced" BUY/SELL-shaped
/// signal for `Hold`, and the mechanism (together with `TradeSignal`'s
/// two constructors) that makes an incomplete BUY/SELL signal
/// unrepresentable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ActionableSide {
    Buy,
    Sell,
}

impl From<ActionableSide> for SignalAction {
    fn from(side: ActionableSide) -> Self {
        match side {
            ActionableSide::Buy => Self::Buy,
            ActionableSide::Sell => Self::Sell,
        }
    }
}
