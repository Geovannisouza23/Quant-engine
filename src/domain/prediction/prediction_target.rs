use std::fmt;

use crate::domain::shared::DomainError;

/// The name of what a model predicts (e.g. `"profitable_trade_20bar"`) —
/// a descriptor, not the predicted value itself (that's
/// `PredictionConfidence`/the numeric fields on `ModelPrediction`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PredictionTarget(String);

impl PredictionTarget {
    pub fn new(value: impl AsRef<str>) -> Result<Self, DomainError> {
        let trimmed = value.as_ref().trim();
        if trimmed.is_empty() {
            return Err(DomainError::InvalidSymbol);
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for PredictionTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}
