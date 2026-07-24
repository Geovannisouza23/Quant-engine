use rust_decimal::Decimal;

use super::atr::true_range;
use super::indicator::{Indicator, IndicatorError};
use crate::domain::market::Candle;
use crate::domain::shared::checked_div;

/// Wilder smoothing shared by `+DM`/`-DM`/`TR`/`DX` — same recurrence
/// `Atr` uses: seed with the simple average of the first `period`
/// values, then `smoothed[i] = (smoothed[i-1] * (period - 1) + v) / period`.
fn wilder_smooth(values: &[Decimal], period: usize) -> Vec<Decimal> {
    if values.len() < period {
        return Vec::new();
    }
    let period_dec = Decimal::from(period);
    #[allow(clippy::indexing_slicing)]
    let mut smoothed =
        checked_div(values[..period].iter().sum(), period_dec).unwrap_or(Decimal::ZERO);
    let mut out = Vec::with_capacity(values.len() - period + 1);
    out.push(smoothed);
    #[allow(clippy::indexing_slicing)]
    for &v in &values[period..] {
        smoothed = checked_div(smoothed * (period_dec - Decimal::ONE) + v, period_dec)
            .unwrap_or(Decimal::ZERO);
        out.push(smoothed);
    }
    out
}

/// Average Directional Index (Wilder). Needs roughly `2 * period`
/// candles of warm-up (smoothing `+DM`/`-DM`/`TR` needs `period`, then
/// smoothing `DX` into `ADX` needs another `period` on top) — the
/// steepest warm-up requirement of any indicator in this module,
/// reflected in how short its front-truncated output is relative to the
/// input.
#[derive(Debug, Clone, Copy)]
pub struct Adx {
    period: usize,
}

impl Adx {
    pub fn new(period: usize) -> Result<Self, IndicatorError> {
        if period == 0 {
            return Err(IndicatorError::InvalidPeriod);
        }
        Ok(Self { period })
    }
}

impl Indicator<&[Candle], Vec<Decimal>> for Adx {
    fn name(&self) -> &'static str {
        "adx"
    }

    fn compute(&self, input: &[Candle]) -> Result<Vec<Decimal>, IndicatorError> {
        if input.len() < 2 {
            return Ok(Vec::new());
        }
        let mut plus_dm = Vec::with_capacity(input.len() - 1);
        let mut minus_dm = Vec::with_capacity(input.len() - 1);
        let mut true_ranges = Vec::with_capacity(input.len() - 1);

        for i in 1..input.len() {
            #[allow(clippy::indexing_slicing)]
            let (current, previous) = (&input[i], &input[i - 1]);
            let up_move = current.high().value() - previous.high().value();
            let down_move = previous.low().value() - current.low().value();
            let plus = if up_move > down_move && up_move > Decimal::ZERO {
                up_move
            } else {
                Decimal::ZERO
            };
            let minus = if down_move > up_move && down_move > Decimal::ZERO {
                down_move
            } else {
                Decimal::ZERO
            };
            plus_dm.push(plus);
            minus_dm.push(minus);
            true_ranges.push(true_range(current, Some(previous)));
        }

        let smoothed_tr = wilder_smooth(&true_ranges, self.period);
        let smoothed_plus_dm = wilder_smooth(&plus_dm, self.period);
        let smoothed_minus_dm = wilder_smooth(&minus_dm, self.period);
        if smoothed_tr.is_empty() {
            return Ok(Vec::new());
        }

        let hundred = Decimal::from(100);
        let dx: Vec<Decimal> = smoothed_tr
            .iter()
            .zip(smoothed_plus_dm.iter())
            .zip(smoothed_minus_dm.iter())
            .map(|((tr, pdm), mdm)| {
                let di_plus = checked_div(*pdm * hundred, *tr).unwrap_or(Decimal::ZERO);
                let di_minus = checked_div(*mdm * hundred, *tr).unwrap_or(Decimal::ZERO);
                checked_div((di_plus - di_minus).abs() * hundred, di_plus + di_minus)
                    .unwrap_or(Decimal::ZERO)
            })
            .collect();

        Ok(wilder_smooth(&dx, self.period))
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
            Quantity::new(dec!(10)).unwrap(),
            true,
        )
        .unwrap()
    }

    #[test]
    fn rejects_zero_period() {
        assert!(Adx::new(0).is_err());
    }

    #[test]
    fn strong_uptrend_yields_bounded_non_negative_adx() {
        let candles: Vec<Candle> = (0..60)
            .map(|i| {
                let base = dec!(100) + Decimal::from(i);
                candle(i, base + dec!(5), base - dec!(2), base + dec!(3))
            })
            .collect();
        let adx = Adx::new(14).unwrap();
        let result = adx.compute(&candles).unwrap();
        assert!(!result.is_empty());
        assert!(result.iter().all(|&v| v >= Decimal::ZERO && v <= dec!(100)));
    }

    #[test]
    fn empty_when_insufficient_data() {
        let candles: Vec<Candle> = (0..5)
            .map(|i| candle(i, dec!(105), dec!(95), dec!(100)))
            .collect();
        let adx = Adx::new(14).unwrap();
        assert!(adx.compute(&candles).unwrap().is_empty());
    }
}
