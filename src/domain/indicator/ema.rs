use rust_decimal::Decimal;

use super::indicator::{Indicator, IndicatorError};
use crate::domain::market::Candle;
use crate::domain::shared::checked_div;

/// Exponential Moving Average, seeded with the SMA of the first `period`
/// closes (the standard convention). Output is front-truncated exactly
/// like `Sma`: `n` candles with `period == p` yields `n - p + 1` values.
#[derive(Debug, Clone, Copy)]
pub struct Ema {
    period: usize,
}

impl Ema {
    pub fn new(period: usize) -> Result<Self, IndicatorError> {
        if period == 0 {
            return Err(IndicatorError::InvalidPeriod);
        }
        Ok(Self { period })
    }

    pub fn period(&self) -> usize {
        self.period
    }

    fn smoothing(&self) -> Decimal {
        // 2 / (period + 1) — never divides by zero since period >= 1.
        checked_div(Decimal::from(2), Decimal::from(self.period + 1)).unwrap_or(Decimal::ZERO)
    }

    /// Computes the series exactly like [`Indicator::compute`], but also
    /// exposes the raw `Vec<Decimal>` for reuse by indicators built on
    /// top of EMA (MACD, EMA-distance features) without forcing them
    /// through the trait's slightly heavier `Candle` input shape.
    pub fn compute_from_closes(&self, closes: &[Decimal]) -> Result<Vec<Decimal>, IndicatorError> {
        if closes.len() < self.period {
            return Ok(Vec::new());
        }
        #[allow(clippy::indexing_slicing)]
        let seed: Decimal = checked_div(
            closes[..self.period].iter().sum(),
            Decimal::from(self.period),
        )
        .unwrap_or(Decimal::ZERO);
        let alpha = self.smoothing();
        let mut out = Vec::with_capacity(closes.len() - self.period + 1);
        out.push(seed);
        let mut previous = seed;
        for &close in &closes[self.period..] {
            let value = (close - previous) * alpha + previous;
            out.push(value);
            previous = value;
        }
        Ok(out)
    }
}

impl Indicator<&[Candle], Vec<Decimal>> for Ema {
    fn name(&self) -> &'static str {
        "ema"
    }

    fn compute(&self, input: &[Candle]) -> Result<Vec<Decimal>, IndicatorError> {
        let closes: Vec<Decimal> = input.iter().map(|c| c.close().value()).collect();
        self.compute_from_closes(&closes)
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
    fn rejects_zero_period() {
        assert!(Ema::new(0).is_err());
    }

    #[test]
    fn seed_equals_sma_of_first_window() {
        let closes = [dec!(1), dec!(2), dec!(3), dec!(4)];
        let ema = Ema::new(3).unwrap();
        let result = ema.compute_from_closes(&closes).unwrap();
        assert_eq!(result[0], dec!(2)); // SMA(1,2,3) = 2
    }

    #[test]
    fn output_length_never_exceeds_input() {
        let candles: Vec<Candle> = (0..50)
            .map(|i| candle_with_close(i, Decimal::from(100 + i)))
            .collect();
        let ema = Ema::new(9).unwrap();
        let result = ema.compute(&candles).unwrap();
        assert!(result.len() <= candles.len());
    }

    #[test]
    fn empty_when_insufficient_data() {
        let candles = vec![candle_with_close(0, dec!(100))];
        let ema = Ema::new(20).unwrap();
        assert!(ema.compute(&candles).unwrap().is_empty());
    }
}
