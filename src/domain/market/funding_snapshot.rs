use rust_decimal::Decimal;

use super::symbol::Symbol;
use crate::domain::shared::Timestamp;

/// A perpetual-futures funding rate observation.
#[derive(Debug, Clone, PartialEq)]
pub struct FundingSnapshot {
    symbol: Symbol,
    funding_rate: Decimal,
    next_funding_time: Timestamp,
    observed_at: Timestamp,
}

impl FundingSnapshot {
    pub fn new(
        symbol: Symbol,
        funding_rate: Decimal,
        next_funding_time: Timestamp,
        observed_at: Timestamp,
    ) -> Self {
        Self {
            symbol,
            funding_rate,
            next_funding_time,
            observed_at,
        }
    }

    pub fn symbol(&self) -> &Symbol {
        &self.symbol
    }
    pub fn funding_rate(&self) -> Decimal {
        self.funding_rate
    }
    pub fn next_funding_time(&self) -> Timestamp {
        self.next_funding_time
    }
    pub fn observed_at(&self) -> Timestamp {
        self.observed_at
    }
}
