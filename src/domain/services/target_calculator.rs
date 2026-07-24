use rust_decimal::Decimal;
use thiserror::Error;

use crate::domain::indicator::{Atr, HighestHigh, Indicator, LowestLow};
use crate::domain::market::Candle;
use crate::domain::shared::Price;
use crate::domain::signal::{ActionableSide, EntryPrice, StopPrice, TargetPrice};

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum TargetCalculationError {
    #[error("not enough candles to calculate a target: needs {minimum}, got {found}")]
    InsufficientData { minimum: usize, found: usize },
    #[error("calculated target price is invalid: {reason}")]
    InvalidResult { reason: String },
}

pub struct TargetContext<'a> {
    pub candles: &'a [Candle],
    pub side: ActionableSide,
    pub entry: EntryPrice,
    pub stop: StopPrice,
}

/// The Quant Engine only ever *suggests* a target — the Trading Core (Go)
/// may reject or adjust it per its own operational rules.
pub trait TargetCalculator: Send + Sync {
    fn calculate(&self, context: &TargetContext) -> Result<TargetPrice, TargetCalculationError>;
}

fn to_target_price(value: Decimal) -> Result<TargetPrice, TargetCalculationError> {
    Price::new(value)
        .map(TargetPrice::new)
        .map_err(|err| TargetCalculationError::InvalidResult {
            reason: err.to_string(),
        })
}

/// `target = entry + ratio * (entry - stop)` for a long, mirrored for a
/// short — a fixed risk:reward multiple of the already-committed stop
/// distance.
pub struct RiskRewardTarget {
    pub ratio: Decimal,
}

impl TargetCalculator for RiskRewardTarget {
    fn calculate(&self, context: &TargetContext) -> Result<TargetPrice, TargetCalculationError> {
        let entry = context.entry.value().value();
        let stop = context.stop.value().value();
        let risk = (entry - stop).abs();
        let reward = risk * self.ratio;
        let value = match context.side {
            ActionableSide::Buy => entry + reward,
            ActionableSide::Sell => entry - reward,
        };
        to_target_price(value)
    }
}

/// `entry + ATR(period) * multiplier` for a long, mirrored for a short.
pub struct AtrTarget {
    pub period: usize,
    pub multiplier: Decimal,
}

impl TargetCalculator for AtrTarget {
    fn calculate(&self, context: &TargetContext) -> Result<TargetPrice, TargetCalculationError> {
        let atr = Atr::new(self.period)
            .map_err(|_| TargetCalculationError::InsufficientData {
                minimum: self.period + 1,
                found: context.candles.len(),
            })?
            .compute(context.candles)
            .map_err(|_| TargetCalculationError::InsufficientData {
                minimum: self.period + 1,
                found: context.candles.len(),
            })?;
        let last_atr = atr
            .last()
            .copied()
            .ok_or(TargetCalculationError::InsufficientData {
                minimum: self.period + 1,
                found: context.candles.len(),
            })?;
        let entry = context.entry.value().value();
        let offset = last_atr * self.multiplier;
        let value = match context.side {
            ActionableSide::Buy => entry + offset,
            ActionableSide::Sell => entry - offset,
        };
        to_target_price(value)
    }
}

/// Targets the most recent swing high (long) or swing low (short) over
/// `lookback` candles — "the price has to clear the last local extreme."
pub struct PrevHighLowTarget {
    pub lookback: usize,
}

impl TargetCalculator for PrevHighLowTarget {
    fn calculate(&self, context: &TargetContext) -> Result<TargetPrice, TargetCalculationError> {
        let value = match context.side {
            ActionableSide::Buy => HighestHigh::new(self.lookback)
                .map_err(|_| TargetCalculationError::InsufficientData {
                    minimum: self.lookback,
                    found: context.candles.len(),
                })?
                .compute(context.candles)
                .ok()
                .and_then(|v| v.last().copied()),
            ActionableSide::Sell => LowestLow::new(self.lookback)
                .map_err(|_| TargetCalculationError::InsufficientData {
                    minimum: self.lookback,
                    found: context.candles.len(),
                })?
                .compute(context.candles)
                .ok()
                .and_then(|v| v.last().copied()),
        }
        .ok_or(TargetCalculationError::InsufficientData {
            minimum: self.lookback,
            found: context.candles.len(),
        })?;
        to_target_price(value)
    }
}

/// The same swing-extreme mechanism as `PrevHighLowTarget`, but over a
/// longer, independently configurable `lookback` — modeling a broader
/// structural support/resistance zone rather than the immediately
/// preceding local extreme. Kept as a distinct policy so the two
/// lookback horizons can be tuned independently per strategy.
pub struct SupportResistanceTarget {
    pub lookback: usize,
}

impl TargetCalculator for SupportResistanceTarget {
    fn calculate(&self, context: &TargetContext) -> Result<TargetPrice, TargetCalculationError> {
        PrevHighLowTarget {
            lookback: self.lookback,
        }
        .calculate(context)
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;

    use super::*;
    use crate::domain::market::{Symbol, Timeframe};
    use crate::domain::shared::{Quantity, Timestamp};

    fn candle(minute: i64, high: Decimal, low: Decimal, close: Decimal) -> Candle {
        let open_time = Timestamp::new(chrono::DateTime::from_timestamp(minute * 60, 0).unwrap());
        let close_time =
            Timestamp::new(chrono::DateTime::from_timestamp((minute + 1) * 60, 0).unwrap());
        Candle::new(
            Symbol::new("BTCUSDT").unwrap(),
            Timeframe::M1,
            open_time,
            close_time,
            Price::new(close).unwrap(),
            Price::new(high).unwrap(),
            Price::new(low).unwrap(),
            Price::new(close).unwrap(),
            Quantity::new(dec!(10)).unwrap(),
            true,
        )
        .unwrap()
    }

    fn candles(n: i64) -> Vec<Candle> {
        (0..n)
            .map(|i| {
                candle(
                    i,
                    dec!(105) + Decimal::from(i),
                    dec!(95) + Decimal::from(i),
                    dec!(100) + Decimal::from(i),
                )
            })
            .collect()
    }

    #[test]
    fn risk_reward_target_scales_with_ratio() {
        let calc = RiskRewardTarget { ratio: dec!(2) };
        let ctx = TargetContext {
            candles: &candles(5),
            side: ActionableSide::Buy,
            entry: EntryPrice::new(Price::new(dec!(100)).unwrap()),
            stop: StopPrice::new(Price::new(dec!(95)).unwrap()),
        };
        let target = calc.calculate(&ctx).unwrap();
        // risk = 5, reward = 10 -> target = 110
        assert_eq!(target.value().value(), dec!(110));
    }

    #[test]
    fn risk_reward_target_mirrors_for_short() {
        let calc = RiskRewardTarget { ratio: dec!(1) };
        let ctx = TargetContext {
            candles: &candles(5),
            side: ActionableSide::Sell,
            entry: EntryPrice::new(Price::new(dec!(100)).unwrap()),
            stop: StopPrice::new(Price::new(dec!(105)).unwrap()),
        };
        let target = calc.calculate(&ctx).unwrap();
        assert_eq!(target.value().value(), dec!(95));
    }
}
