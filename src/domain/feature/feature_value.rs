use std::fmt;

use rust_decimal::Decimal;

/// A feature's value. `Categorical` exists because `news_severity`/
/// `news_sentiment` are string enums on the wire (mirroring
/// trading-core's already-accepted `event_assessment.schema.json`:
/// `severity: LOW|MEDIUM|HIGH|CRITICAL`, `direction: BULLISH|BEARISH|
/// NEUTRAL`) — not every feature reduces to a `Decimal`. `Bool` is
/// reserved, unused by the initial feature set, kept so the enum doesn't
/// need a breaking `FeatureSchema` version bump the first time a
/// boolean-shaped feature is added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FeatureValue {
    Numeric(Decimal),
    Categorical(String),
    Bool(bool),
}

impl FeatureValue {
    pub fn as_numeric(&self) -> Option<Decimal> {
        match self {
            Self::Numeric(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_categorical(&self) -> Option<&str> {
        match self {
            Self::Categorical(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(v) => Some(*v),
            _ => None,
        }
    }

    /// Canonical string form used by `FeatureSet::deterministic_hash` —
    /// stable across the enum variants so hashing doesn't depend on
    /// which variant a given feature happens to be.
    pub fn canonical_string(&self) -> String {
        match self {
            Self::Numeric(v) => v.normalize().to_string(),
            Self::Categorical(v) => v.clone(),
            Self::Bool(v) => v.to_string(),
        }
    }
}

impl fmt::Display for FeatureValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.canonical_string())
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;

    use super::*;

    #[test]
    fn numeric_normalizes_trailing_zeros_for_hashing() {
        let a = FeatureValue::Numeric(dec!(1.50));
        let b = FeatureValue::Numeric(dec!(1.5));
        assert_eq!(a.canonical_string(), b.canonical_string());
    }
}
