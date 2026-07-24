use rust_decimal::Decimal;

use super::ema::Ema;
use super::indicator::{Indicator, IndicatorError};
use crate::domain::market::Candle;

/// MACD's output has three aligned series, not one — the reason it isn't
/// squeezed into the `Vec<Decimal>` shape the single-series indicators
/// share. `signal_line`/`histogram` are shorter than `macd_line` (they
/// need `signal` extra warm-up bars on top of it); all three are
/// front-truncated, never `None`-padded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacdOutput {
    pub macd_line: Vec<Decimal>,
    pub signal_line: Vec<Decimal>,
    /// Aligned to `signal_line` — `histogram[i] == macd_line[macd_line.len() - signal_line.len() + i] - signal_line[i]`.
    pub histogram: Vec<Decimal>,
}

#[derive(Debug, Clone, Copy)]
pub struct Macd {
    fast: usize,
    slow: usize,
    signal: usize,
}

impl Macd {
    pub fn new(fast: usize, slow: usize, signal: usize) -> Result<Self, IndicatorError> {
        if fast == 0 || slow == 0 || signal == 0 {
            return Err(IndicatorError::InvalidPeriod);
        }
        if fast >= slow {
            return Err(IndicatorError::InvalidParameters {
                indicator: "macd",
                reason: "fast period must be smaller than slow period",
            });
        }
        Ok(Self { fast, slow, signal })
    }

    pub fn standard() -> Self {
        // Unwrap is safe: these are fixed, known-valid literals, not
        // caller-controlled input.
        #[allow(clippy::unwrap_used)]
        Self::new(12, 26, 9).unwrap()
    }
}

impl Indicator<&[Candle], MacdOutput> for Macd {
    fn name(&self) -> &'static str {
        "macd"
    }

    fn compute(&self, input: &[Candle]) -> Result<MacdOutput, IndicatorError> {
        let closes: Vec<Decimal> = input.iter().map(|c| c.close().value()).collect();
        let fast_ema = Ema::new(self.fast)?.compute_from_closes(&closes)?;
        let slow_ema = Ema::new(self.slow)?.compute_from_closes(&closes)?;

        if slow_ema.is_empty() {
            return Ok(MacdOutput {
                macd_line: Vec::new(),
                signal_line: Vec::new(),
                histogram: Vec::new(),
            });
        }

        let offset = self.slow - self.fast;
        #[allow(clippy::indexing_slicing)]
        let fast_aligned = &fast_ema[offset..];
        let macd_line: Vec<Decimal> = fast_aligned
            .iter()
            .zip(slow_ema.iter())
            .map(|(f, s)| f - s)
            .collect();

        let signal_line = Ema::new(self.signal)?.compute_from_closes(&macd_line)?;
        let histogram = if signal_line.is_empty() {
            Vec::new()
        } else {
            let macd_offset = macd_line.len() - signal_line.len();
            #[allow(clippy::indexing_slicing)]
            macd_line[macd_offset..]
                .iter()
                .zip(signal_line.iter())
                .map(|(m, s)| m - s)
                .collect()
        };

        Ok(MacdOutput {
            macd_line,
            signal_line,
            histogram,
        })
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal::Decimal;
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
    fn rejects_fast_greater_or_equal_to_slow() {
        assert!(Macd::new(26, 12, 9).is_err());
        assert!(Macd::new(12, 12, 9).is_err());
    }

    #[test]
    fn empty_when_insufficient_data() {
        let candles: Vec<Candle> = (0..5).map(|i| candle_with_close(i, dec!(100))).collect();
        let macd = Macd::standard();
        let result = macd.compute(&candles).unwrap();
        assert!(result.macd_line.is_empty());
    }

    #[test]
    fn histogram_equals_macd_minus_signal() {
        let candles: Vec<Candle> = (0..80)
            .map(|i| candle_with_close(i, Decimal::from(100 + (i % 10))))
            .collect();
        let macd = Macd::standard();
        let result = macd.compute(&candles).unwrap();
        assert!(!result.histogram.is_empty());
        let macd_offset = result.macd_line.len() - result.signal_line.len();
        for (i, h) in result.histogram.iter().enumerate() {
            assert_eq!(
                *h,
                result.macd_line[macd_offset + i] - result.signal_line[i]
            );
        }
    }
}
