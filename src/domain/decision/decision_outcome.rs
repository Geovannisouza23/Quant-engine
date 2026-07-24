use chrono::Duration;
use rust_decimal::Decimal;

use crate::domain::shared::{Price, Quantity, Timestamp};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitReason {
    Stop,
    Target,
    ManualClose,
    RiskManagerClose,
    EndOfData,
}

/// What actually happened to a decision after it left the Quant Engine —
/// reported back by the Trading Core via `RegisterDecisionOutcome`,
/// potentially minutes to days later. Every field is `Option` until the
/// outcome arrives; a `DecisionOutcome` with `order_created == false`
/// never has the rest populated.
#[derive(Debug, Clone, Copy)]
pub struct DecisionOutcome {
    pub order_created: bool,
    pub executed: bool,
    pub entry_price: Option<Price>,
    pub exit_price: Option<Price>,
    pub quantity: Option<Quantity>,
    pub fees: Option<Decimal>,
    pub slippage: Option<Decimal>,
    pub pnl: Option<Decimal>,
    pub mfe: Option<Decimal>,
    pub mae: Option<Decimal>,
    pub exit_reason: Option<ExitReason>,
    pub entered_at: Option<Timestamp>,
    pub exited_at: Option<Timestamp>,
}

impl DecisionOutcome {
    pub fn not_executed() -> Self {
        Self {
            order_created: false,
            executed: false,
            entry_price: None,
            exit_price: None,
            quantity: None,
            fees: None,
            slippage: None,
            pnl: None,
            mfe: None,
            mae: None,
            exit_reason: None,
            entered_at: None,
            exited_at: None,
        }
    }

    pub fn holding_period(&self) -> Option<Duration> {
        match (self.entered_at, self.exited_at) {
            (Some(entered), Some(exited)) => Some(exited.value() - entered.value()),
            _ => None,
        }
    }

    pub fn is_profitable(&self) -> Option<bool> {
        self.pnl.map(|pnl| pnl > Decimal::ZERO)
    }
}
