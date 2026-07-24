use rust_decimal::Decimal;
use thiserror::Error;

use crate::domain::indicator::{Atr, HighestHigh, Indicator, LowestLow, StdDev};
use crate::domain::market::Candle;
use crate::domain::shared::{Percentage, Price};
use crate::domain::signal::{ActionableSide, EntryPrice, StopPrice};

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum StopCalculationError {
    #[error("not enough candles to calculate a stop: needs {minimum}, got {found}")]
    InsufficientData { minimum: usize, found: usize },
    #[error("calculated stop price is invalid: {reason}")]
    InvalidResult { reason: String },
}

pub struct StopContext<'a> {
    pub candles: &'a [Candle],
    pub side: ActionableSide,
    pub entry: EntryPrice,
}

/// The Quant Engine only ever *suggests* a stop — the Trading Core (Go)
/// may reject or adjust it per its own operational rules.
pub trait StopCalculator: Send + Sync {
    fn calculate(&self, context: &StopContext) -> Result<StopPrice, StopCalculationError>;
}

fn to_stop_price(value: Decimal) -> Result<StopPrice, StopCalculationError> {
    Price::new(value)
        .map(StopPrice::new)
        .map_err(|err| StopCalculationError::InvalidResult {
            reason: err.to_string(),
        })
}

/// `entry * (1 - pct)` for a long, `entry * (1 + pct)` for a short.
pub struct FixedPercentageStop {
    pub percentage: Percentage,
}

impl StopCalculator for FixedPercentageStop {
    fn calculate(&self, context: &StopContext) -> Result<StopPrice, StopCalculationError> {
        let entry = context.entry.value().value();
        let offset = entry * self.percentage.value();
        let value = match context.side {
            ActionableSide::Buy => entry - offset,
            ActionableSide::Sell => entry + offset,
        };
        to_stop_price(value)
    }
}

/// `entry - ATR(period) * multiplier` for a long, `entry + ATR(period) *
/// multiplier` for a short.
pub struct AtrStop {
    pub period: usize,
    pub multiplier: Decimal,
}

impl StopCalculator for AtrStop {
    fn calculate(&self, context: &StopContext) -> Result<StopPrice, StopCalculationError> {
        let atr = Atr::new(self.period)
            .map_err(|_| StopCalculationError::InsufficientData {
                minimum: self.period + 1,
                found: context.candles.len(),
            })?
            .compute(context.candles)
            .map_err(|_| StopCalculationError::InsufficientData {
                minimum: self.period + 1,
                found: context.candles.len(),
            })?;
        let last_atr = atr
            .last()
            .copied()
            .ok_or(StopCalculationError::InsufficientData {
                minimum: self.period + 1,
                found: context.candles.len(),
            })?;
        let entry = context.entry.value().value();
        let offset = last_atr * self.multiplier;
        let value = match context.side {
            ActionableSide::Buy => entry - offset,
            ActionableSide::Sell => entry + offset,
        };
        to_stop_price(value)
    }
}

/// Places the stop at the most recent swing low (long) or swing high
/// (short) over `lookback` candles.
pub struct SwingStop {
    pub lookback: usize,
}

impl StopCalculator for SwingStop {
    fn calculate(&self, context: &StopContext) -> Result<StopPrice, StopCalculationError> {
        let value = match context.side {
            ActionableSide::Buy => LowestLow::new(self.lookback)
                .map_err(|_| StopCalculationError::InsufficientData {
                    minimum: self.lookback,
                    found: context.candles.len(),
                })?
                .compute(context.candles)
                .ok()
                .and_then(|v| v.last().copied()),
            ActionableSide::Sell => HighestHigh::new(self.lookback)
                .map_err(|_| StopCalculationError::InsufficientData {
                    minimum: self.lookback,
                    found: context.candles.len(),
                })?
                .compute(context.candles)
                .ok()
                .and_then(|v| v.last().copied()),
        }
        .ok_or(StopCalculationError::InsufficientData {
            minimum: self.lookback,
            found: context.candles.len(),
        })?;
        to_stop_price(value)
    }
}

/// `entry - StdDev(period) * multiplier` for a long, the mirror for a
/// short — distinct from `AtrStop` in using close-to-close standard
/// deviation as the volatility measure instead of true-range-based ATR.
pub struct VolatilityStop {
    pub period: usize,
    pub multiplier: Decimal,
}

impl StopCalculator for VolatilityStop {
    fn calculate(&self, context: &StopContext) -> Result<StopPrice, StopCalculationError> {
        let std_dev = StdDev::new(self.period)
            .map_err(|_| StopCalculationError::InsufficientData {
                minimum: self.period,
                found: context.candles.len(),
            })?
            .compute(context.candles)
            .map_err(|_| StopCalculationError::InsufficientData {
                minimum: self.period,
                found: context.candles.len(),
            })?;
        let last = std_dev
            .last()
            .copied()
            .ok_or(StopCalculationError::InsufficientData {
                minimum: self.period,
                found: context.candles.len(),
            })?;
        let entry = context.entry.value().value();
        let offset = last * self.multiplier;
        let value = match context.side {
            ActionableSide::Buy => entry - offset,
            ActionableSide::Sell => entry + offset,
        };
        to_stop_price(value)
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
    fn fixed_percentage_stop_is_below_entry_for_long() {
        let calc = FixedPercentageStop {
            percentage: Percentage::new(dec!(0.01)),
        };
        let ctx = StopContext {
            candles: &candles(5),
            side: ActionableSide::Buy,
            entry: EntryPrice::new(Price::new(dec!(100)).unwrap()),
        };
        let stop = calc.calculate(&ctx).unwrap();
        assert!(stop.value().value() < dec!(100));
    }

    #[test]
    fn fixed_percentage_stop_is_above_entry_for_short() {
        let calc = FixedPercentageStop {
            percentage: Percentage::new(dec!(0.01)),
        };
        let ctx = StopContext {
            candles: &candles(5),
            side: ActionableSide::Sell,
            entry: EntryPrice::new(Price::new(dec!(100)).unwrap()),
        };
        let stop = calc.calculate(&ctx).unwrap();
        assert!(stop.value().value() > dec!(100));
    }

    #[test]
    fn atr_stop_requires_enough_candles() {
        let calc = AtrStop {
            period: 14,
            multiplier: dec!(2),
        };
        let ctx = StopContext {
            candles: &candles(3),
            side: ActionableSide::Buy,
            entry: EntryPrice::new(Price::new(dec!(100)).unwrap()),
        };
        assert!(calc.calculate(&ctx).is_err());
    }

    #[test]
    fn swing_stop_uses_lowest_low_for_long() {
        let calc = SwingStop { lookback: 5 };
        let candle_data = candles(10);
        let ctx = StopContext {
            candles: &candle_data,
            side: ActionableSide::Buy,
            entry: EntryPrice::new(Price::new(dec!(110)).unwrap()),
        };
        let stop = calc.calculate(&ctx).unwrap();
        assert!(stop.value().value() < dec!(110));
    }
}
