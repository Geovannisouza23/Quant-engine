use rust_decimal::Decimal;

use super::indicator::{Indicator, IndicatorError};
use crate::domain::market::Candle;
use crate::domain::shared::checked_div;

/// Volume-Weighted Average Price over a rolling window:
/// `sum(typical_price * volume) / sum(volume)`, where
/// `typical_price = (high + low + close) / 3`. Front-truncated like
/// `Sma`. `None`-equivalent (skipped) whenever a window's total volume is
/// zero — `checked_div` guards it, never a panic.
#[derive(Debug, Clone, Copy)]
pub struct Vwap {
    period: usize,
}

impl Vwap {
    pub fn new(period: usize) -> Result<Self, IndicatorError> {
        if period == 0 {
            return Err(IndicatorError::InvalidPeriod);
        }
        Ok(Self { period })
    }
}

impl Indicator<&[Candle], Vec<Decimal>> for Vwap {
    fn name(&self) -> &'static str {
        "vwap"
    }

    fn compute(&self, input: &[Candle]) -> Result<Vec<Decimal>, IndicatorError> {
        if input.len() < self.period {
            return Ok(Vec::new());
        }
        let three = Decimal::from(3);
        let typical_and_volume: Vec<(Decimal, Decimal)> = input
            .iter()
            .map(|c| {
                let typical = checked_div(
                    c.high().value() + c.low().value() + c.close().value(),
                    three,
                )
                .unwrap_or(c.close().value());
                (typical, c.volume().value())
            })
            .collect();

        Ok(typical_and_volume
            .windows(self.period)
            .map(|window| {
                let volume_sum: Decimal = window.iter().map(|(_, v)| *v).sum();
                let weighted_sum: Decimal = window.iter().map(|(p, v)| *p * *v).sum();
                checked_div(weighted_sum, volume_sum).unwrap_or(Decimal::ZERO)
            })
            .collect())
    }
}

/// `(close - vwap) / vwap` for the most recent point — the
/// `vwap_distance` feature. A thin convenience over `Vwap::compute`'s
/// last value; kept here rather than duplicated in `feature_calculator`.
pub fn distance_from_last(
    input: &[Candle],
    period: usize,
) -> Result<Option<Decimal>, IndicatorError> {
    let vwap = Vwap::new(period)?.compute(input)?;
    let Some(&last_vwap) = vwap.last() else {
        return Ok(None);
    };
    let Some(last_close) = input.last().map(|c| c.close().value()) else {
        return Ok(None);
    };
    Ok(checked_div(last_close - last_vwap, last_vwap))
}

#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;

    use super::*;
    use crate::domain::market::{Symbol, Timeframe};
    use crate::domain::shared::{Price, Quantity, Timestamp};

    fn candle(minute: i64, close: Decimal, volume: Decimal) -> Candle {
        let open_time = Timestamp::new(chrono::DateTime::from_timestamp(minute * 60, 0).unwrap());
        let close_time =
            Timestamp::new(chrono::DateTime::from_timestamp((minute + 1) * 60, 0).unwrap());
        Candle::new(
            Symbol::new("BTCUSDT").unwrap(),
            Timeframe::M1,
            open_time,
            close_time,
            Price::new(close).unwrap(),
            Price::new(close + dec!(1)).unwrap(),
            Price::new(close - dec!(1)).unwrap(),
            Price::new(close).unwrap(),
            Quantity::new(volume).unwrap(),
            true,
        )
        .unwrap()
    }

    #[test]
    fn constant_price_series_vwap_equals_price() {
        let candles: Vec<Candle> = (0..10).map(|i| candle(i, dec!(100), dec!(5))).collect();
        let vwap = Vwap::new(5).unwrap();
        let result = vwap.compute(&candles).unwrap();
        assert!(result.iter().all(|&v| v == dec!(100)));
    }

    #[test]
    fn zero_volume_window_does_not_panic() {
        let candles: Vec<Candle> = (0..5).map(|i| candle(i, dec!(100), dec!(0))).collect();
        let vwap = Vwap::new(3).unwrap();
        let result = vwap.compute(&candles).unwrap();
        assert!(result.iter().all(|&v| v == Decimal::ZERO));
    }
}
