use std::fmt;

use rust_decimal::Decimal;

use crate::domain::shared::{DomainError, parse_decimal_str};

/// A confidence score bounded to `[0, 1]`. Distinct from the unbounded
/// `Percentage` VO — a fee rate or drawdown percentage can exceed 100%,
/// a confidence score never can.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Confidence(Decimal);

impl Confidence {
    pub fn new(value: Decimal) -> Result<Self, DomainError> {
        if value < Decimal::ZERO || value > Decimal::ONE {
            return Err(DomainError::InvalidConfidence {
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
}

impl fmt::Display for Confidence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;

    use super::*;

    #[test]
    fn accepts_boundary_values() {
        assert!(Confidence::new(Decimal::ZERO).is_ok());
        assert!(Confidence::new(Decimal::ONE).is_ok());
    }

    #[test]
    fn rejects_out_of_range() {
        assert!(Confidence::new(dec!(-0.01)).is_err());
        assert!(Confidence::new(dec!(1.01)).is_err());
    }
}
