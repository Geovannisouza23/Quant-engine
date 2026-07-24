use rust_decimal::Decimal;

use super::indicator::{Indicator, IndicatorError};
use crate::domain::market::Candle;
use crate::domain::shared::checked_div;

/// Rolling Simple Moving Average of volume. Front-truncated like `Sma`.
#[derive(Debug, Clone, Copy)]
pub struct VolumeMovingAverage {
    period: usize,
}

impl VolumeMovingAverage {
    pub fn new(period: usize) -> Result<Self, IndicatorError> {
        if period == 0 {
            return Err(IndicatorError::InvalidPeriod);
        }
        Ok(Self { period })
    }
}

impl Indicator<&[Candle], Vec<Decimal>> for VolumeMovingAverage {
    fn name(&self) -> &'static str {
        "volume_moving_average"
    }

    fn compute(&self, input: &[Candle]) -> Result<Vec<Decimal>, IndicatorError> {
        if input.len() < self.period {
            return Ok(Vec::new());
        }
        let volumes: Vec<Decimal> = input.iter().map(|c| c.volume().value()).collect();
        let n = Decimal::from(self.period);
        Ok(volumes
            .windows(self.period)
            .map(|w| checked_div(w.iter().sum(), n).unwrap_or(Decimal::ZERO))
            .collect())
    }
}

/// Scalar average volume over the trailing `lookback` candles (or the
/// whole slice if shorter) — the denominator of the `volume_ratio`
/// feature (`current_volume / average_volume`). `None` when `input` is
/// empty.
pub fn average_volume(input: &[Candle], lookback: usize) -> Option<Decimal> {
    if input.is_empty() || lookback == 0 {
        return None;
    }
    let start = input.len().saturating_sub(lookback);
    #[allow(clippy::indexing_slicing)]
    let window = &input[start..];
    let n = Decimal::from(window.len());
    checked_div(window.iter().map(|c| c.volume().value()).sum(), n)
}

/// `current_volume / average_volume(lookback)` — the `volume_ratio`
/// feature itself. `None` when there is no prior data or average volume
/// is zero.
pub fn volume_ratio(input: &[Candle], lookback: usize) -> Option<Decimal> {
    let current = input.last()?.volume().value();
    let avg = average_volume(input, lookback)?;
    checked_div(current, avg)
}

#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;

    use super::*;
    use crate::domain::market::{Symbol, Timeframe};
    use crate::domain::shared::{Price, Quantity, Timestamp};

    fn candle(minute: i64, volume: Decimal) -> Candle {
        let open_time = Timestamp::new(chrono::DateTime::from_timestamp(minute * 60, 0).unwrap());
        let close_time =
            Timestamp::new(chrono::DateTime::from_timestamp((minute + 1) * 60, 0).unwrap());
        Candle::new(
            Symbol::new("BTCUSDT").unwrap(),
            Timeframe::M1,
            open_time,
            close_time,
            Price::new(dec!(100)).unwrap(),
            Price::new(dec!(101)).unwrap(),
            Price::new(dec!(99)).unwrap(),
            Price::new(dec!(100)).unwrap(),
            Quantity::new(volume).unwrap(),
            true,
        )
        .unwrap()
    }

    #[test]
    fn constant_volume_moving_average_equals_volume() {
        let candles: Vec<Candle> = (0..10).map(|i| candle(i, dec!(50))).collect();
        let vma = VolumeMovingAverage::new(5).unwrap();
        let result = vma.compute(&candles).unwrap();
        assert!(result.iter().all(|&v| v == dec!(50)));
    }

    #[test]
    fn volume_ratio_is_one_for_constant_volume() {
        let candles: Vec<Candle> = (0..10).map(|i| candle(i, dec!(50))).collect();
        assert_eq!(volume_ratio(&candles, 5), Some(dec!(1)));
    }

    #[test]
    fn average_volume_none_for_empty_input() {
        assert_eq!(average_volume(&[], 5), None);
    }
}
