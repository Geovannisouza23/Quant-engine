use rust_decimal::Decimal;

use super::indicator::{Indicator, IndicatorError};
use crate::domain::market::Candle;
use crate::domain::shared::checked_div;

/// Price Momentum: `close[i] - close[i - period]`, an absolute
/// difference (as opposed to `RateOfChange`'s percentage). Front
/// truncated: `n` candles with `period == p` yields `n - p` values.
#[derive(Debug, Clone, Copy)]
pub struct Momentum {
    period: usize,
}

impl Momentum {
    pub fn new(period: usize) -> Result<Self, IndicatorError> {
        if period == 0 {
            return Err(IndicatorError::InvalidPeriod);
        }
        Ok(Self { period })
    }
}

impl Indicator<&[Candle], Vec<Decimal>> for Momentum {
    fn name(&self) -> &'static str {
        "momentum"
    }

    fn compute(&self, input: &[Candle]) -> Result<Vec<Decimal>, IndicatorError> {
        if input.len() <= self.period {
            return Ok(Vec::new());
        }
        let closes: Vec<Decimal> = input.iter().map(|c| c.close().value()).collect();
        let mut out = Vec::with_capacity(closes.len() - self.period);
        for i in self.period..closes.len() {
            #[allow(clippy::indexing_slicing)]
            out.push(closes[i] - closes[i - self.period]);
        }
        Ok(out)
    }
}

/// Rate of Change: the same "compare to `period` bars ago" arithmetic as
/// `Momentum`, expressed as a percentage instead of an absolute
/// difference — grouped in the same file as its closest conceptual
/// relative.
#[derive(Debug, Clone, Copy)]
pub struct RateOfChange {
    period: usize,
}

impl RateOfChange {
    pub fn new(period: usize) -> Result<Self, IndicatorError> {
        if period == 0 {
            return Err(IndicatorError::InvalidPeriod);
        }
        Ok(Self { period })
    }
}

impl Indicator<&[Candle], Vec<Decimal>> for RateOfChange {
    fn name(&self) -> &'static str {
        "rate_of_change"
    }

    fn compute(&self, input: &[Candle]) -> Result<Vec<Decimal>, IndicatorError> {
        if input.len() <= self.period {
            return Ok(Vec::new());
        }
        let closes: Vec<Decimal> = input.iter().map(|c| c.close().value()).collect();
        let mut out = Vec::with_capacity(closes.len() - self.period);
        for i in self.period..closes.len() {
            #[allow(clippy::indexing_slicing)]
            let previous = closes[i - self.period];
            #[allow(clippy::indexing_slicing)]
            let current = closes[i];
            out.push(
                checked_div(current - previous, previous).unwrap_or(Decimal::ZERO)
                    * Decimal::from(100),
            );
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
    fn momentum_computes_absolute_difference() {
        let closes = [dec!(100), dec!(105), dec!(103), dec!(110)];
        let candles: Vec<Candle> = closes
            .iter()
            .enumerate()
            .map(|(i, &c)| candle_with_close(i as i64, c))
            .collect();
        let result = Momentum::new(1).unwrap().compute(&candles).unwrap();
        assert_eq!(result, vec![dec!(5), dec!(-2), dec!(7)]);
    }

    #[test]
    fn roc_computes_percentage_change() {
        let closes = [dec!(100), dec!(105), dec!(110), dec!(99)];
        let candles: Vec<Candle> = closes
            .iter()
            .enumerate()
            .map(|(i, &c)| candle_with_close(i as i64, c))
            .collect();
        let result = RateOfChange::new(1).unwrap().compute(&candles).unwrap();
        assert_eq!(result[0], dec!(5)); // 100 -> 105 = +5%
    }

    #[test]
    fn empty_when_insufficient_data() {
        let candles = vec![candle_with_close(0, dec!(100))];
        assert!(
            Momentum::new(5)
                .unwrap()
                .compute(&candles)
                .unwrap()
                .is_empty()
        );
    }
}
