use std::fmt;

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use super::decimal::parse_decimal_str;
use super::error::DomainError;

/// A non-negative, finite quantity (of an asset, of candles, etc.). See
/// `Price`'s doc comment for why this derives `Serialize`/`Deserialize`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Quantity(Decimal);

impl Quantity {
    pub fn new(value: Decimal) -> Result<Self, DomainError> {
        if value < Decimal::ZERO {
            return Err(DomainError::InvalidQuantity {
                value: value.to_string(),
            });
        }
        Ok(Self(value))
    }

    pub fn parse(value: &str) -> Result<Self, DomainError> {
        Self::new(parse_decimal_str(value)?)
    }

    pub fn zero() -> Self {
        Self(Decimal::ZERO)
    }

    pub fn value(&self) -> Decimal {
        self.0
    }

    pub fn is_zero(&self) -> bool {
        self.0.is_zero()
    }
}

impl fmt::Display for Quantity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;

    use super::*;

    #[test]
    fn accepts_zero() {
        assert!(Quantity::new(Decimal::ZERO).is_ok());
    }

    #[test]
    fn accepts_positive() {
        assert!(Quantity::new(dec!(3.5)).is_ok());
    }

    #[test]
    fn rejects_negative() {
        assert!(Quantity::new(dec!(-0.001)).is_err());
    }
}
