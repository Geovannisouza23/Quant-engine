use rust_decimal::Decimal;

use super::indicator::{Indicator, IndicatorError};
use crate::domain::market::Candle;
use crate::domain::shared::checked_div;

/// Relative Strength Index (Wilder smoothing). Always in `[0, 100]`.
/// Output is front-truncated: `n` candles with `period == p` yields
/// `n - p` values (needs `p + 1` closes to produce the first value, one
/// more than `Sma`/`Ema` because RSI is computed from *differences*
/// between consecutive closes).
#[derive(Debug, Clone, Copy)]
pub struct Rsi {
    period: usize,
}

impl Rsi {
    pub fn new(period: usize) -> Result<Self, IndicatorError> {
        if period == 0 {
            return Err(IndicatorError::InvalidPeriod);
        }
        Ok(Self { period })
    }
}

impl Indicator<&[Candle], Vec<Decimal>> for Rsi {
    fn name(&self) -> &'static str {
        "rsi"
    }

    fn compute(&self, input: &[Candle]) -> Result<Vec<Decimal>, IndicatorError> {
        if input.len() < self.period + 1 {
            return Ok(Vec::new());
        }
        let closes: Vec<Decimal> = input.iter().map(|c| c.close().value()).collect();
        let mut gains = Vec::with_capacity(closes.len() - 1);
        let mut losses = Vec::with_capacity(closes.len() - 1);
        for window in closes.windows(2) {
            #[allow(clippy::indexing_slicing)]
            let delta = window[1] - window[0];
            if delta > Decimal::ZERO {
                gains.push(delta);
                losses.push(Decimal::ZERO);
            } else {
                gains.push(Decimal::ZERO);
                losses.push(-delta);
            }
        }

        let period_dec = Decimal::from(self.period);
        #[allow(clippy::indexing_slicing)]
        let mut avg_gain =
            checked_div(gains[..self.period].iter().sum(), period_dec).unwrap_or(Decimal::ZERO);
        #[allow(clippy::indexing_slicing)]
        let mut avg_loss =
            checked_div(losses[..self.period].iter().sum(), period_dec).unwrap_or(Decimal::ZERO);

        let mut out = Vec::with_capacity(gains.len() - self.period + 1);
        out.push(rsi_from_averages(avg_gain, avg_loss));

        for i in self.period..gains.len() {
            #[allow(clippy::indexing_slicing)]
            {
                avg_gain = checked_div(
                    avg_gain * (period_dec - Decimal::ONE) + gains[i],
                    period_dec,
                )
                .unwrap_or(Decimal::ZERO);
                avg_loss = checked_div(
                    avg_loss * (period_dec - Decimal::ONE) + losses[i],
                    period_dec,
                )
                .unwrap_or(Decimal::ZERO);
            }
            out.push(rsi_from_averages(avg_gain, avg_loss));
        }

        Ok(out)
    }
}

fn rsi_from_averages(avg_gain: Decimal, avg_loss: Decimal) -> Decimal {
    if avg_loss.is_zero() {
        // No losses in the window at all -> maximally overbought.
        return Decimal::from(100);
    }
    let rs = checked_div(avg_gain, avg_loss).unwrap_or(Decimal::ZERO);
    Decimal::from(100) - checked_div(Decimal::from(100), Decimal::ONE + rs).unwrap_or(Decimal::ZERO)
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
        assert!(Rsi::new(0).is_err());
    }

    #[test]
    fn all_gains_yields_100() {
        let candles: Vec<Candle> = (0..20)
            .map(|i| candle_with_close(i, Decimal::from(100 + i)))
            .collect();
        let rsi = Rsi::new(14).unwrap();
        let result = rsi.compute(&candles).unwrap();
        assert!(result.iter().all(|&v| v == dec!(100)));
    }

    #[test]
    fn all_losses_yields_0() {
        let candles: Vec<Candle> = (0..20)
            .map(|i| candle_with_close(i, Decimal::from(200 - i)))
            .collect();
        let rsi = Rsi::new(14).unwrap();
        let result = rsi.compute(&candles).unwrap();
        assert!(result.iter().all(|&v| v == dec!(0)));
    }

    #[test]
    fn always_within_0_to_100() {
        let closes = [
            100, 102, 101, 105, 103, 108, 107, 110, 106, 109, 111, 108, 112, 115, 110, 118, 116,
            120, 119, 125,
        ];
        let candles: Vec<Candle> = closes
            .iter()
            .enumerate()
            .map(|(i, &c)| candle_with_close(i as i64, Decimal::from(c)))
            .collect();
        let rsi = Rsi::new(14).unwrap();
        let result = rsi.compute(&candles).unwrap();
        assert!(result.iter().all(|&v| v >= Decimal::ZERO && v <= dec!(100)));
        assert!(!result.is_empty());
    }
}
