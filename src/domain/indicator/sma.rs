use rust_decimal::Decimal;

use super::indicator::{Indicator, IndicatorError};
use crate::domain::market::Candle;
use crate::domain::shared::checked_div;

/// Simple Moving Average. Output is front-truncated: `compute` over `n`
/// candles with `period == p` returns `n - p + 1` values (empty if
/// `n < p`), one per closing price from index `p - 1` onward — never
/// `None`-padded.
#[derive(Debug, Clone, Copy)]
pub struct Sma {
    period: usize,
}

impl Sma {
    pub fn new(period: usize) -> Result<Self, IndicatorError> {
        if period == 0 {
            return Err(IndicatorError::InvalidPeriod);
        }
        Ok(Self { period })
    }

    pub fn period(&self) -> usize {
        self.period
    }
}

impl Indicator<&[Candle], Vec<Decimal>> for Sma {
    fn name(&self) -> &'static str {
        "sma"
    }

    fn compute(&self, input: &[Candle]) -> Result<Vec<Decimal>, IndicatorError> {
        if input.len() < self.period {
            return Ok(Vec::new());
        }
        let closes: Vec<Decimal> = input.iter().map(|c| c.close().value()).collect();
        let mut out = Vec::with_capacity(closes.len() - self.period + 1);
        let mut window_sum: Decimal = closes[..self.period].iter().sum();
        #[allow(clippy::indexing_slicing)]
        out.push(checked_div(window_sum, Decimal::from(self.period)).unwrap_or(Decimal::ZERO));
        for i in self.period..closes.len() {
            #[allow(clippy::indexing_slicing)]
            {
                window_sum += closes[i] - closes[i - self.period];
            }
            out.push(checked_div(window_sum, Decimal::from(self.period)).unwrap_or(Decimal::ZERO));
        }
        Ok(out)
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
        let hi = close.max(dec!(1)) + dec!(10);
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
        assert!(Sma::new(0).is_err());
    }

    #[test]
    fn returns_empty_when_insufficient_data() {
        let candles = vec![candle_with_close(0, dec!(100))];
        let sma = Sma::new(5).unwrap();
        assert!(sma.compute(&candles).unwrap().is_empty());
    }

    #[test]
    fn computes_expected_average() {
        let closes = [dec!(1), dec!(2), dec!(3), dec!(4), dec!(5)];
        let candles: Vec<Candle> = closes
            .iter()
            .enumerate()
            .map(|(i, &c)| candle_with_close(i as i64, c))
            .collect();
        let sma = Sma::new(3).unwrap();
        let result = sma.compute(&candles).unwrap();
        // windows: [1,2,3]=2, [2,3,4]=3, [3,4,5]=4
        assert_eq!(result, vec![dec!(2), dec!(3), dec!(4)]);
    }

    #[test]
    fn output_never_longer_than_input() {
        let candles: Vec<Candle> = (0..20)
            .map(|i| candle_with_close(i, Decimal::from(100 + i)))
            .collect();
        let sma = Sma::new(7).unwrap();
        let result = sma.compute(&candles).unwrap();
        assert!(result.len() <= candles.len());
    }
}
