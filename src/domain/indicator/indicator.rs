use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum IndicatorError {
    #[error("period must be greater than zero")]
    InvalidPeriod,
    #[error("{indicator} needs at least {minimum} candles, got {found}")]
    InsufficientData {
        indicator: &'static str,
        minimum: usize,
        found: usize,
    },
    #[error("invalid parameters for {indicator}: {reason}")]
    InvalidParameters {
        indicator: &'static str,
        reason: &'static str,
    },
}

/// Deliberately not forced to a single, uniform `Input`/`Output` shape:
/// most indicators here are `Indicator<&[Candle], Vec<Decimal>>` (one
/// value per candle once enough warm-up data exists, front-truncated —
/// never `None`-padded), but MACD and Bollinger Bands have genuinely
/// richer, multi-series outputs that a forced-uniform trait would only
/// obscure behind an enum or a tuple.
pub trait Indicator<Input, Output> {
    fn name(&self) -> &'static str;
    fn compute(&self, input: Input) -> Result<Output, IndicatorError>;
}
