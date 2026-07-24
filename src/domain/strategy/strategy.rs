use std::fmt;

use crate::domain::market::MarketRegime;
use crate::domain::shared::DomainError;

use super::context::StrategyContext;
use super::result::StrategyResult;

/// A non-empty strategy identifier (e.g. `"momentum"`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StrategyName(String);

impl StrategyName {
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

impl fmt::Display for StrategyName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// A semver-ish, opaque strategy version string (e.g. `"1.0.0"`). Kept as
/// a validated wrapper rather than a bare `String` so mismatched
/// strategy/version pairs can't be silently constructed.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StrategyVersion(String);

impl StrategyVersion {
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

impl fmt::Display for StrategyVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, thiserror::Error, Clone, PartialEq, Eq)]
pub enum StrategyError {
    #[error("strategy '{name}' requires at least {minimum} candles, got {found}")]
    InsufficientCandles {
        name: String,
        minimum: usize,
        found: usize,
    },
    #[error("indicator error in strategy '{name}': {source}")]
    Indicator {
        name: String,
        #[source]
        source: crate::domain::indicator::IndicatorError,
    },
    #[error("stop calculation failed for strategy '{name}': {reason}")]
    StopCalculation { name: String, reason: String },
    #[error("target calculation failed for strategy '{name}': {reason}")]
    TargetCalculation { name: String, reason: String },
    #[error("signal construction failed for strategy '{name}': {source}")]
    Signal {
        name: String,
        #[source]
        source: crate::domain::signal::SignalError,
    },
}

/// A quantitative strategy. Pure: no I/O, no database, no NATS, no order
/// execution, no position sizing, no balance lookup — it only turns a
/// `StrategyContext` into a candidate `StrategyResult`.
pub trait TradingStrategy: Send + Sync {
    fn name(&self) -> &StrategyName;
    fn version(&self) -> &StrategyVersion;
    fn minimum_candles(&self) -> usize;
    /// Regimes this strategy declares itself compatible with. An empty
    /// slice means "compatible with every regime" (see
    /// `MarketRegime::compatible_with`).
    fn compatible_regimes(&self) -> &[MarketRegime];
    fn evaluate(&self, context: &StrategyContext) -> Result<StrategyResult, StrategyError>;
}
