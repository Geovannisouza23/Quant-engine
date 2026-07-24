//! The one place a wire decimal-string becomes a [`Decimal`]. Every gRPC
//! mapper and every domain constructor that accepts a raw string routes
//! through [`parse_decimal_str`] so "reject NaN / reject infinite / reject
//! malformed" is enforced exactly once.

use rust_decimal::Decimal;
use rust_decimal::prelude::{FromPrimitive, ToPrimitive};

use super::error::DomainError;

pub use rust_decimal::Decimal as DecimalValue;

/// Parses a wire decimal string into a [`Decimal`], rejecting anything
/// that isn't a plain finite decimal literal. `rust_decimal` itself has no
/// NaN/infinity representation, so a successful parse is already finite —
/// this function's job is turning a malformed string into a typed error
/// instead of a panic.
pub fn parse_decimal_str(value: &str) -> Result<Decimal, DomainError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(DomainError::DecimalParse {
            value: value.to_string(),
            reason: "empty string".to_string(),
        });
    }
    trimmed
        .parse::<Decimal>()
        .map_err(|err| DomainError::DecimalParse {
            value: value.to_string(),
            reason: err.to_string(),
        })
}

/// Divides `numerator / denominator`, returning `None` instead of
/// panicking when `denominator` is zero. Domain code must always use this
/// (or `Decimal::checked_div` directly) instead of the bare `/` operator,
/// which panics on a zero divisor.
pub fn checked_div(numerator: Decimal, denominator: Decimal) -> Option<Decimal> {
    numerator.checked_div(denominator)
}

/// Explicit, validated `f64 -> Decimal` conversion. `rust_decimal`'s
/// `maths` feature covers almost every statistical need natively on
/// `Decimal`, so this is the rare, isolated edge — never an implicit
/// `as` cast. Rejects NaN and infinite inputs.
pub fn decimal_from_f64(value: f64) -> Result<Decimal, DomainError> {
    if !value.is_finite() {
        return Err(DomainError::NonFinite {
            value: value.to_string(),
        });
    }
    Decimal::from_f64(value).ok_or_else(|| DomainError::DecimalParse {
        value: value.to_string(),
        reason: "does not fit in a Decimal".to_string(),
    })
}

/// Explicit, validated `Decimal -> f64` conversion, documenting the
/// precision loss inherent in the cast (a 96-bit mantissa does not fit
/// losslessly into a 52-bit `f64` mantissa for large/high-precision
/// values). Rejects the (structurally impossible for `Decimal`, checked
/// anyway for defense-in-depth) case where the cast produces a
/// non-finite `f64`.
pub fn decimal_to_f64(value: Decimal) -> Result<f64, DomainError> {
    let converted = value.to_f64().ok_or_else(|| DomainError::DecimalParse {
        value: value.to_string(),
        reason: "does not fit in f64".to_string(),
    })?;
    if !converted.is_finite() {
        return Err(DomainError::NonFinite {
            value: converted.to_string(),
        });
    }
    Ok(converted)
}

#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;

    use super::*;

    #[test]
    fn parses_plain_decimal() {
        assert_eq!(parse_decimal_str("123.456").unwrap(), dec!(123.456));
    }

    #[test]
    fn parses_negative_decimal() {
        assert_eq!(parse_decimal_str("-0.001").unwrap(), dec!(-0.001));
    }

    #[test]
    fn rejects_empty_string() {
        assert!(parse_decimal_str("").is_err());
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_decimal_str("not-a-number").is_err());
    }

    #[test]
    fn rejects_nan_literal() {
        assert!(parse_decimal_str("NaN").is_err());
    }

    #[test]
    fn rejects_infinity_literal() {
        assert!(parse_decimal_str("inf").is_err());
        assert!(parse_decimal_str("infinity").is_err());
    }

    #[test]
    fn checked_div_zero_denominator_is_none() {
        assert_eq!(checked_div(dec!(10), dec!(0)), None);
    }

    #[test]
    fn checked_div_normal_case() {
        assert_eq!(checked_div(dec!(10), dec!(4)), Some(dec!(2.5)));
    }
}
