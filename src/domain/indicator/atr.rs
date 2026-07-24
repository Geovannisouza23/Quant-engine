use rust_decimal::Decimal;

use super::indicator::{Indicator, IndicatorError};
use crate::domain::market::Candle;
use crate::domain::shared::checked_div;

/// True Range of a single candle relative to the previous candle's
/// close: `max(high - low, |high - prev_close|, |low - prev_close|)`.
/// For the very first candle in a series (no previous close), this
/// degrades to the candle's own `high - low`.
pub fn true_range(current: &Candle, previous: Option<&Candle>) -> Decimal {
    let high_low = current.high().value() - current.low().value();
    let Some(previous) = previous else {
        return high_low;
    };
    let prev_close = previous.close().value();
    let high_prev_close = (current.high().value() - prev_close).abs();
    let low_prev_close = (current.low().value() - prev_close).abs();
    high_low.max(high_prev_close).max(low_prev_close)
}

/// Average True Range (Wilder smoothing). Never negative — `true_range`
/// is a max of non-negative terms, and the smoothing average of
/// non-negative values stays non-negative.
#[derive(Debug, Clone, Copy)]
pub struct Atr {
    period: usize,
}

impl Atr {
    pub fn new(period: usize) -> Result<Self, IndicatorError> {
        if period == 0 {
            return Err(IndicatorError::InvalidPeriod);
        }
        Ok(Self { period })
    }
}

impl Indicator<&[Candle], Vec<Decimal>> for Atr {
    fn name(&self) -> &'static str {
        "atr"
    }

    fn compute(&self, input: &[Candle]) -> Result<Vec<Decimal>, IndicatorError> {
        if input.len() < self.period + 1 {
            return Ok(Vec::new());
        }
        let true_ranges: Vec<Decimal> = input
            .iter()
            .enumerate()
            .map(|(i, candle)| true_range(candle, i.checked_sub(1).and_then(|j| input.get(j))))
            .collect();

        let period_dec = Decimal::from(self.period);
        // Skip index 0 (no previous candle for it) — Wilder's seed is the
        // simple average of the first `period` true ranges starting at 1.
        #[allow(clippy::indexing_slicing)]
        let mut atr = checked_div(true_ranges[1..=self.period].iter().sum(), period_dec)
            .unwrap_or(Decimal::ZERO);
        let mut out = Vec::with_capacity(true_ranges.len() - self.period);
        out.push(atr);
        for &tr in &true_ranges[self.period + 1..] {
            atr = checked_div(atr * (period_dec - Decimal::ONE) + tr, period_dec)
                .unwrap_or(Decimal::ZERO);
            out.push(atr);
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
            Quantity::new(dec!(1)).unwrap(),
            true,
        )
        .unwrap()
    }

    #[test]
    fn rejects_zero_period() {
        assert!(Atr::new(0).is_err());
    }

    #[test]
    fn true_range_without_previous_is_high_minus_low() {
        let c = candle(0, dec!(110), dec!(90), dec!(100));
        assert_eq!(true_range(&c, None), dec!(20));
    }

    #[test]
    fn atr_is_never_negative() {
        let candles: Vec<Candle> = (0..30)
            .map(|i| {
                let base = Decimal::from(100 + (i % 7));
                candle(i, base + dec!(5), base - dec!(5), base)
            })
            .collect();
        let atr = Atr::new(14).unwrap();
        let result = atr.compute(&candles).unwrap();
        assert!(result.iter().all(|&v| v >= Decimal::ZERO));
        assert!(!result.is_empty());
    }
}
