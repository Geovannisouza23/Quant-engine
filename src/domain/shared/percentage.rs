use std::fmt;

use rust_decimal::Decimal;

use super::decimal::parse_decimal_str;
use super::error::DomainError;

/// A finite decimal ratio (e.g. `0.02` == 2%). Unlike `Confidence`
/// (`domain::signal`), `Percentage` is not bounded to `[0, 1]` — a fee
/// rate, slippage, or drawdown percentage can legitimately exceed 100% or
/// be negative (a positive-return percentage). Bounded newtypes that wrap
/// `Percentage` (e.g. `FeeRate`) add their own range check at construction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Percentage(Decimal);

impl Percentage {
    /// `Decimal` has no NaN/infinity representation, so any `Decimal`
    /// value is already "finite" — this constructor exists so every VO in
    /// the crate has a validating `new`, and so a future caller
    /// constructing from `f64` is forced through `decimal_from_f64` first
    /// (which does reject NaN/infinite).
    pub fn new(value: Decimal) -> Self {
        Self(value)
    }

    pub fn parse(value: &str) -> Result<Self, DomainError> {
        Ok(Self::new(parse_decimal_str(value)?))
    }

    pub fn zero() -> Self {
        Self(Decimal::ZERO)
    }

    pub fn value(&self) -> Decimal {
        self.0
    }
}

impl fmt::Display for Percentage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;

    use super::*;

    #[test]
    fn accepts_negative_and_over_one() {
        assert_eq!(Percentage::new(dec!(-0.5)).value(), dec!(-0.5));
        assert_eq!(Percentage::new(dec!(1.5)).value(), dec!(1.5));
    }
}
