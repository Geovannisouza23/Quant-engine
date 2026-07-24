use std::fmt;

use crate::domain::shared::DomainError;

/// A trading pair symbol (e.g. `BTCUSDT`). Normalized to uppercase at
/// construction so `"btcusdt"` and `"BTCUSDT"` compare equal — silent
/// case-mismatch bugs across a candle series would otherwise be possible.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Symbol(String);

impl Symbol {
    pub fn new(value: impl AsRef<str>) -> Result<Self, DomainError> {
        let trimmed = value.as_ref().trim();
        if trimmed.is_empty() || !trimmed.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err(DomainError::InvalidSymbol);
        }
        Ok(Self(trimmed.to_ascii_uppercase()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Symbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_to_uppercase() {
        assert_eq!(Symbol::new("btcusdt").unwrap().as_str(), "BTCUSDT");
    }

    #[test]
    fn rejects_empty() {
        assert!(Symbol::new("").is_err());
        assert!(Symbol::new("   ").is_err());
    }

    #[test]
    fn rejects_non_alphanumeric() {
        assert!(Symbol::new("BTC/USDT").is_err());
    }

    #[test]
    fn equality_is_case_insensitive_via_normalization() {
        assert_eq!(
            Symbol::new("ethusdt").unwrap(),
            Symbol::new("ETHUSDT").unwrap()
        );
    }
}
