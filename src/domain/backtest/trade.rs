use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::domain::shared::{Price, Quantity, Timestamp};
use crate::domain::signal::ActionableSide;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExitReason {
    Stop,
    Target,
    /// The backtest ran out of candles with the position still open — it
    /// is closed at the final candle's close as a mark-to-market exit.
    EndOfData,
}

/// A completed simulated trade. `pnl` is net of `fees` and `slippage`
/// (both already subtracted) — never a value fees/slippage could
/// increase, which is what the "a higher fee/worse slippage can never
/// improve net profit" property test (`tests/property`) checks against
/// the whole backtest, not just a single `Trade`. `Serialize`/
/// `Deserialize` derived for the Postgres-JSONB-persistence reason
/// documented on `domain::shared::Price`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trade {
    pub side: ActionableSide,
    pub entry_price: Price,
    pub exit_price: Price,
    pub quantity: Quantity,
    pub entered_at: Timestamp,
    pub exited_at: Timestamp,
    pub pnl: Decimal,
    pub fees: Decimal,
    pub slippage: Decimal,
    pub exit_reason: ExitReason,
    pub mfe: Decimal,
    pub mae: Decimal,
}

impl Trade {
    pub fn is_winner(&self) -> bool {
        self.pnl > Decimal::ZERO
    }
    pub fn is_loser(&self) -> bool {
        self.pnl < Decimal::ZERO
    }
    pub fn holding_period(&self) -> chrono::Duration {
        self.exited_at.value() - self.entered_at.value()
    }
}
