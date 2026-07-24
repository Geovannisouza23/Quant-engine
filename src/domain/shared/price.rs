use std::fmt;

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use super::decimal::parse_decimal_str;
use super::error::DomainError;

/// A strictly positive, finite monetary price. `rust_decimal::Decimal` has
/// no NaN/infinity representation, so validation here is just "> 0".
///
/// `Serialize`/`Deserialize` are derived here as a pragmatic, narrow
/// exception to "domain avoids serde when possible" — this is
/// specifically for `infrastructure::repository::postgres`'s JSONB
/// persistence boundary, not for wire/protobuf concerns (those still go
/// through `application::dto` + `application::mapper`, which never
/// touch this derive). `#[serde(transparent)]` serializes as the bare
/// decimal, not a single-element array.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Price(Decimal);

impl Price {
    pub fn new(value: Decimal) -> Result<Self, DomainError> {
        if value <= Decimal::ZERO {
            return Err(DomainError::InvalidPrice {
                value: value.to_string(),
            });
        }
        Ok(Self(value))
    }

    pub fn parse(value: &str) -> Result<Self, DomainError> {
        Self::new(parse_decimal_str(value)?)
    }

    pub fn value(&self) -> Decimal {
        self.0
    }
}

impl fmt::Display for Price {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;

    use super::*;

    #[test]
    fn accepts_positive_value() {
        assert!(Price::new(dec!(100.5)).is_ok());
    }

    #[test]
    fn rejects_zero() {
        assert!(Price::new(Decimal::ZERO).is_err());
    }

    #[test]
    fn rejects_negative() {
        assert!(Price::new(dec!(-1)).is_err());
    }

    #[test]
    fn parses_from_wire_string() {
        assert_eq!(Price::parse("42.10").unwrap().value(), dec!(42.10));
    }

    #[test]
    fn rejects_malformed_string() {
        assert!(Price::parse("abc").is_err());
    }
}
