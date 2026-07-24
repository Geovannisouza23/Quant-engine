use std::fmt;

use rust_decimal::Decimal;

use crate::domain::shared::DomainError;

/// A model-predicted probability/confidence, bounded to `[0, 1]` — used
/// for `success_probability`, `stop_probability`, and the prediction's
/// own `confidence` field on `ModelPrediction`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PredictionConfidence(Decimal);

impl PredictionConfidence {
    pub fn new(value: Decimal) -> Result<Self, DomainError> {
        if value < Decimal::ZERO || value > Decimal::ONE {
            return Err(DomainError::InvalidConfidence {
                value: value.to_string(),
            });
        }
        Ok(Self(value))
    }

    pub fn value(&self) -> Decimal {
        self.0
    }
}

impl TryFrom<Decimal> for PredictionConfidence {
    type Error = DomainError;
    fn try_from(value: Decimal) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl fmt::Display for PredictionConfidence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}
