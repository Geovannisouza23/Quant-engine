use rust_decimal::{Decimal, MathematicalOps};

use super::indicator::{Indicator, IndicatorError};
use crate::domain::market::Candle;
use crate::domain::shared::checked_div;

/// Population standard deviation of a fixed-size window, computed over
/// `Decimal` via `rust_decimal`'s `maths` feature (`Decimal::sqrt`) — no
/// `f64` involved. Returns `Decimal::ZERO` in the (structurally
/// impossible for a non-negative variance, checked anyway) case
/// `Decimal::sqrt` fails.
fn window_std_dev(window: &[Decimal]) -> Decimal {
    if window.is_empty() {
        return Decimal::ZERO;
    }
    let n = Decimal::from(window.len());
    let mean = checked_div(window.iter().sum(), n).unwrap_or(Decimal::ZERO);
    let variance = checked_div(window.iter().map(|v| (*v - mean) * (*v - mean)).sum(), n)
        .unwrap_or(Decimal::ZERO);
    variance.sqrt().unwrap_or(Decimal::ZERO)
}

/// Standard Deviation of closes over a rolling window. Front-truncated
/// like `Sma`.
#[derive(Debug, Clone, Copy)]
pub struct StdDev {
    period: usize,
}

impl StdDev {
    pub fn new(period: usize) -> Result<Self, IndicatorError> {
        if period == 0 {
            return Err(IndicatorError::InvalidPeriod);
        }
        Ok(Self { period })
    }
}

impl Indicator<&[Candle], Vec<Decimal>> for StdDev {
    fn name(&self) -> &'static str {
        "std_dev"
    }

    fn compute(&self, input: &[Candle]) -> Result<Vec<Decimal>, IndicatorError> {
        if input.len() < self.period {
            return Ok(Vec::new());
        }
        let closes: Vec<Decimal> = input.iter().map(|c| c.close().value()).collect();
        Ok(closes.windows(self.period).map(window_std_dev).collect())
    }
}

/// Highest High / Lowest Low over a rolling window — the natural
/// neighbors of a bands-style indicator, and the swing-structure inputs
/// `Breakout`/`TrendFollowing` strategies and `StopCalculator`s consume.
#[derive(Debug, Clone, Copy)]
pub struct HighestHigh {
    period: usize,
}

impl HighestHigh {
    pub fn new(period: usize) -> Result<Self, IndicatorError> {
        if period == 0 {
            return Err(IndicatorError::InvalidPeriod);
        }
        Ok(Self { period })
    }
}

impl Indicator<&[Candle], Vec<Decimal>> for HighestHigh {
    fn name(&self) -> &'static str {
        "highest_high"
    }

    fn compute(&self, input: &[Candle]) -> Result<Vec<Decimal>, IndicatorError> {
        if input.len() < self.period {
            return Ok(Vec::new());
        }
        let highs: Vec<Decimal> = input.iter().map(|c| c.high().value()).collect();
        Ok(highs
            .windows(self.period)
            .map(|w| w.iter().copied().fold(Decimal::MIN, Decimal::max))
            .collect())
    }
}

#[derive(Debug, Clone, Copy)]
pub struct LowestLow {
    period: usize,
}

impl LowestLow {
    pub fn new(period: usize) -> Result<Self, IndicatorError> {
        if period == 0 {
            return Err(IndicatorError::InvalidPeriod);
        }
        Ok(Self { period })
    }
}

impl Indicator<&[Candle], Vec<Decimal>> for LowestLow {
    fn name(&self) -> &'static str {
        "lowest_low"
    }

    fn compute(&self, input: &[Candle]) -> Result<Vec<Decimal>, IndicatorError> {
        if input.len() < self.period {
            return Ok(Vec::new());
        }
        let lows: Vec<Decimal> = input.iter().map(|c| c.low().value()).collect();
        Ok(lows
            .windows(self.period)
            .map(|w| w.iter().copied().fold(Decimal::MAX, Decimal::min))
            .collect())
    }
}

/// Bollinger Bands: `middle = SMA(period)`, `upper/lower = middle ±
/// multiplier * StdDev(period)`. A richer, three-series output — same
/// reasoning as `MacdOutput` for not forcing it into `Vec<Decimal>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BollingerBands {
    pub middle: Vec<Decimal>,
    pub upper: Vec<Decimal>,
    pub lower: Vec<Decimal>,
}

impl BollingerBands {
    /// `(upper - lower) / middle` per point — the bandwidth feature used
    /// by regime detection (Bollinger expansion) and the
    /// `bollinger_width` feature.
    pub fn width(&self) -> Vec<Decimal> {
        self.upper
            .iter()
            .zip(self.lower.iter())
            .zip(self.middle.iter())
            .map(|((u, l), m)| checked_div(*u - *l, *m).unwrap_or(Decimal::ZERO))
            .collect()
    }

    /// `(price - lower) / (upper - lower)` — where within the bands a
    /// given price sits, in `[0, 1]` for a price inside the bands. Used
    /// by the `bollinger_position` feature.
    pub fn position_of(&self, index: usize, price: Decimal) -> Option<Decimal> {
        let upper = *self.upper.get(index)?;
        let lower = *self.lower.get(index)?;
        checked_div(price - lower, upper - lower)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Bollinger {
    period: usize,
    multiplier: Decimal,
}

impl Bollinger {
    pub fn new(period: usize, multiplier: Decimal) -> Result<Self, IndicatorError> {
        if period == 0 {
            return Err(IndicatorError::InvalidPeriod);
        }
        if multiplier <= Decimal::ZERO {
            return Err(IndicatorError::InvalidParameters {
                indicator: "bollinger",
                reason: "multiplier must be positive",
            });
        }
        Ok(Self { period, multiplier })
    }
}

impl Indicator<&[Candle], BollingerBands> for Bollinger {
    fn name(&self) -> &'static str {
        "bollinger"
    }

    fn compute(&self, input: &[Candle]) -> Result<BollingerBands, IndicatorError> {
        if input.len() < self.period {
            return Ok(BollingerBands {
                middle: Vec::new(),
                upper: Vec::new(),
                lower: Vec::new(),
            });
        }
        let closes: Vec<Decimal> = input.iter().map(|c| c.close().value()).collect();
        let mut middle = Vec::with_capacity(closes.len() - self.period + 1);
        let mut upper = Vec::with_capacity(middle.capacity());
        let mut lower = Vec::with_capacity(middle.capacity());
        for window in closes.windows(self.period) {
            let n = Decimal::from(window.len());
            let mean = checked_div(window.iter().sum(), n).unwrap_or(Decimal::ZERO);
            let std_dev = window_std_dev(window);
            middle.push(mean);
            upper.push(mean + self.multiplier * std_dev);
            lower.push(mean - self.multiplier * std_dev);
        }
        Ok(BollingerBands {
            middle,
            upper,
            lower,
        })
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;

    use super::*;
    use crate::domain::market::{Symbol, Timeframe};
    use crate::domain::shared::{Price, Quantity, Timestamp};

    fn candle_with_close(minute: i64, close: Decimal) -> Candle {
        let open_time = Timestamp::new(chrono::DateTime::from_timestamp(minute * 60, 0).unwrap());
        let close_time =
            Timestamp::new(chrono::DateTime::from_timestamp((minute + 1) * 60, 0).unwrap());
        let hi = close + dec!(10);
        let lo = (close - dec!(10)).max(dec!(0.0001));
        Candle::new(
            Symbol::new("BTCUSDT").unwrap(),
            Timeframe::M1,
            open_time,
            close_time,
            Price::new(close).unwrap(),
            Price::new(hi).unwrap(),
            Price::new(lo).unwrap(),
            Price::new(close).unwrap(),
            Quantity::new(dec!(1)).unwrap(),
            true,
        )
        .unwrap()
    }

    #[test]
    fn std_dev_of_constant_series_is_zero() {
        let candles: Vec<Candle> = (0..10).map(|i| candle_with_close(i, dec!(100))).collect();
        let sd = StdDev::new(5).unwrap();
        let result = sd.compute(&candles).unwrap();
        assert!(result.iter().all(|&v| v == Decimal::ZERO));
    }

    #[test]
    fn std_dev_never_negative() {
        let candles: Vec<Candle> = (0..30)
            .map(|i| candle_with_close(i, Decimal::from(100 + (i * 7) % 13)))
            .collect();
        let sd = StdDev::new(10).unwrap();
        let result = sd.compute(&candles).unwrap();
        assert!(result.iter().all(|&v| v >= Decimal::ZERO));
    }

    #[test]
    fn bollinger_upper_never_below_lower() {
        let candles: Vec<Candle> = (0..30)
            .map(|i| candle_with_close(i, Decimal::from(100 + (i * 3) % 17)))
            .collect();
        let bb = Bollinger::new(20, dec!(2)).unwrap();
        let result = bb.compute(&candles).unwrap();
        for (u, l) in result.upper.iter().zip(result.lower.iter()) {
            assert!(u >= l);
        }
    }

    #[test]
    fn bollinger_rejects_non_positive_multiplier() {
        assert!(Bollinger::new(20, Decimal::ZERO).is_err());
        assert!(Bollinger::new(20, dec!(-1)).is_err());
    }

    #[test]
    fn highest_high_and_lowest_low_bracket_the_window() {
        let candles: Vec<Candle> = (0..10)
            .map(|i| candle_with_close(i, Decimal::from(100 + (i * 5) % 11)))
            .collect();
        let hh = HighestHigh::new(5).unwrap().compute(&candles).unwrap();
        let ll = LowestLow::new(5).unwrap().compute(&candles).unwrap();
        for (h, l) in hh.iter().zip(ll.iter()) {
            assert!(h >= l);
        }
    }
}
