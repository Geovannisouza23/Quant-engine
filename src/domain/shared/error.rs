use thiserror::Error;

/// Aggregates the validation errors every Value Object in `domain::shared`
/// can raise. Call sites that cross multiple VOs (e.g. `Candle::new`)
/// collect these via `#[from]`.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum DomainError {
    #[error("price must be a finite positive value, got {value}")]
    InvalidPrice { value: String },

    #[error("quantity must be a finite, non-negative value, got {value}")]
    InvalidQuantity { value: String },

    #[error("percentage must be a finite value, got {value}")]
    InvalidPercentage { value: String },

    #[error("confidence must be within [0, 1], got {value}")]
    InvalidConfidence { value: String },

    #[error("symbol must be a non-empty, uppercase-normalizable string")]
    InvalidSymbol,

    #[error("unsupported timeframe: {value}")]
    InvalidTimeframe { value: String },

    #[error("failed to parse decimal from '{value}': {reason}")]
    DecimalParse { value: String, reason: String },

    #[error("value must be finite (no NaN, no infinity), got {value}")]
    NonFinite { value: String },

    #[error("id must be a valid, non-nil UUID")]
    InvalidIdentifier,

    #[error("candle series must contain at least one candle")]
    EmptySeries,
}
