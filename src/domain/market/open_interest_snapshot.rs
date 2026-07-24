use rust_decimal::Decimal;

use super::symbol::Symbol;
use crate::domain::shared::Timestamp;

/// An open-interest observation. `change_from` feeds the OI-change
/// feature — a pure function of two snapshots, no infrastructure.
#[derive(Debug, Clone, PartialEq)]
pub struct OpenInterestSnapshot {
    symbol: Symbol,
    open_interest: Decimal,
    observed_at: Timestamp,
}

impl OpenInterestSnapshot {
    pub fn new(symbol: Symbol, open_interest: Decimal, observed_at: Timestamp) -> Self {
        Self {
            symbol,
            open_interest,
            observed_at,
        }
    }

    pub fn symbol(&self) -> &Symbol {
        &self.symbol
    }
    pub fn open_interest(&self) -> Decimal {
        self.open_interest
    }
    pub fn observed_at(&self) -> Timestamp {
        self.observed_at
    }

    pub fn change_from(&self, previous: &OpenInterestSnapshot) -> Decimal {
        self.open_interest - previous.open_interest
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;

    use super::*;

    #[test]
    fn change_from_computes_delta() {
        let a = OpenInterestSnapshot::new(
            Symbol::new("BTCUSDT").unwrap(),
            dec!(1000),
            Timestamp::now(),
        );
        let b = OpenInterestSnapshot::new(
            Symbol::new("BTCUSDT").unwrap(),
            dec!(1200),
            Timestamp::now(),
        );
        assert_eq!(b.change_from(&a), dec!(200));
    }
}
