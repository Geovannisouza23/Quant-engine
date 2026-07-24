use rust_decimal::Decimal;

use crate::domain::market::{Symbol, Timeframe};
use crate::domain::shared::{DomainError, Percentage, Price};

/// The capital a backtest starts with. A `Price`-shaped value (strictly
/// positive), but kept as its own newtype rather than reusing `Price`
/// directly so a caller can't pass a candle's price where starting
/// capital is expected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InitialCapital(Price);

impl InitialCapital {
    pub fn new(value: Price) -> Self {
        Self(value)
    }
    pub fn value(&self) -> Price {
        self.0
    }
}

/// A trading fee expressed as a fraction of notional (e.g. `0.001` =
/// 0.1%), bounded to `[0, 1]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FeeRate(Percentage);

impl FeeRate {
    pub fn new(value: Percentage) -> Result<Self, DomainError> {
        if value.value() < Decimal::ZERO || value.value() > Decimal::ONE {
            return Err(DomainError::InvalidPercentage {
                value: value.to_string(),
            });
        }
        Ok(Self(value))
    }
    pub fn zero() -> Self {
        Self(Percentage::zero())
    }
    pub fn value(&self) -> Percentage {
        self.0
    }
}

/// Adverse price slippage applied to fills, expressed as a fraction of
/// price (e.g. `0.0005` = 5 bps), bounded to `[0, 1]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slippage(Percentage);

impl Slippage {
    pub fn new(value: Percentage) -> Result<Self, DomainError> {
        if value.value() < Decimal::ZERO || value.value() > Decimal::ONE {
            return Err(DomainError::InvalidPercentage {
                value: value.to_string(),
            });
        }
        Ok(Self(value))
    }
    pub fn zero() -> Self {
        Self(Percentage::zero())
    }
    pub fn value(&self) -> Percentage {
        self.0
    }
}

/// Scalar simulation parameters for a backtest run. The strategy and
/// execution model are supplied separately to `BacktestEngine::new`
/// (trait objects don't belong in a `Clone`-able configuration value) —
/// composed explicitly at the call site, never stored here.
///
/// `risk_per_trade` sizes each position as a fraction of *current*
/// equity risked (distance from entry to stop) — this is the backtest
/// engine's own, fully self-contained simulation bookkeeping. It is not
/// the "final position size" the spec forbids the Quant Engine from
/// deciding for *real* trading — that constraint is about the live
/// Trading Core/Risk Manager boundary, which a historical simulation
/// never touches.
#[derive(Debug, Clone)]
pub struct BacktestConfiguration {
    pub symbol: Symbol,
    pub timeframe: Timeframe,
    pub initial_capital: InitialCapital,
    pub fee_rate: FeeRate,
    pub slippage: Slippage,
    pub allow_short: bool,
    pub risk_per_trade: Percentage,
}
