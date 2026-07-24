use std::collections::HashSet;

use chrono::{DateTime, Duration, Utc};
use rust_decimal::Decimal;

use super::candle::Candle;
use super::symbol::Symbol;
use super::timeframe::Timeframe;
use crate::domain::shared::{DomainError, Percentage, Timestamp, checked_div};

/// One entry in a `MarketDataQualityReport`, describing exactly which of
/// the 20-point market-data validation checklist a series failed.
///
/// Checklist items 8–14 (OHLC ordering, non-negative volume, positive
/// prices) and 17–18 (no NaN/infinity) are enforced structurally by
/// `Candle`/`Price`/`Quantity` construction and therefore never appear
/// here — an ill-formed `Candle` cannot exist in a `CandleSeries` at all.
/// Item 19 (oversized payload) is enforced at the interfaces/grpc
/// boundary before a `CandleSeries` is ever built.
#[derive(Debug, Clone, PartialEq)]
pub enum QualityIssue {
    InsufficientCandles {
        minimum: usize,
        found: usize,
    },
    DuplicateTimestamp {
        at: Timestamp,
    },
    OutOfOrder {
        at: Timestamp,
    },
    GapDetected {
        after: Timestamp,
        expected: Duration,
        actual: Duration,
    },
    UnclosedCandle {
        at: Timestamp,
    },
    SymbolMismatch {
        expected: Symbol,
        found: Symbol,
    },
    TimeframeMismatch {
        expected: Timeframe,
        found: Timeframe,
    },
    StaleData {
        last_close: Timestamp,
        age: Duration,
    },
}

/// Summary of a `CandleSeries`' data quality — embedded into every
/// `EvaluateSignal`/`CalculateFeatures` response and into each
/// `FeatureSet`, per the spec.
#[derive(Debug, Clone, PartialEq)]
pub struct MarketDataQualityReport {
    pub total_candles: usize,
    pub valid_candles: usize,
    pub duplicate_candles: usize,
    pub gap_count: usize,
    pub out_of_order_candles: usize,
    pub stale_candles: usize,
    pub incomplete_candles: usize,
    pub quality_score: Percentage,
    pub warnings: Vec<QualityIssue>,
}

/// An ordered collection of candles. Non-empty by construction. The sole
/// mechanism through which a strategy or the backtest engine may observe
/// market data is [`CandleSeries::up_to`] / [`CandleSeries::window`] —
/// neither method can return data past the requested index, which is
/// what makes look-ahead bias structurally, not just procedurally,
/// impossible for any caller built on top of this type.
#[derive(Debug, Clone, PartialEq)]
pub struct CandleSeries {
    candles: Vec<Candle>,
}

impl CandleSeries {
    pub fn new(candles: Vec<Candle>) -> Result<Self, DomainError> {
        if candles.is_empty() {
            return Err(DomainError::EmptySeries);
        }
        Ok(Self { candles })
    }

    pub fn candles(&self) -> &[Candle] {
        &self.candles
    }

    pub fn len(&self) -> usize {
        self.candles.len()
    }

    pub fn is_empty(&self) -> bool {
        false // invariant: never empty once constructed
    }

    /// The candles from index `0` up to and including `index`, clamped to
    /// the series length. This is the anti-look-ahead primitive: a caller
    /// evaluating "as of candle `N`" can only ever be handed
    /// `up_to(N)`, which structurally cannot contain candle `N+1`.
    pub fn up_to(&self, index: usize) -> &[Candle] {
        let end = (index + 1).min(self.candles.len());
        &self.candles[..end]
    }

    pub fn window(&self, start: usize, end: usize) -> &[Candle] {
        let end = end.min(self.candles.len());
        let start = start.min(end);
        &self.candles[start..end]
    }

    /// The most recent candle. Safe to call unconditionally — a
    /// `CandleSeries` is never empty.
    pub fn last(&self) -> &Candle {
        #[allow(clippy::indexing_slicing)]
        &self.candles[self.candles.len() - 1]
    }

    pub fn symbol(&self) -> &Symbol {
        self.last().symbol()
    }

    pub fn timeframe(&self) -> Timeframe {
        self.last().timeframe()
    }

    /// Runs the market-data validation checklist against this series and
    /// returns a structured report. Never rejects the series outright —
    /// callers (use cases) decide, from the report's `quality_score` and
    /// `warnings`, whether to proceed, degrade, or reject.
    pub fn validate(
        &self,
        expected_symbol: &Symbol,
        expected_timeframe: Timeframe,
        now: Timestamp,
        max_staleness: Duration,
        minimum_candles: usize,
    ) -> MarketDataQualityReport {
        let mut warnings = Vec::new();
        let mut duplicate_candles = 0usize;
        let mut out_of_order_candles = 0usize;
        let mut incomplete_candles = 0usize;
        let mut gap_count = 0usize;
        let mut mismatched = 0usize;

        if self.candles.len() < minimum_candles {
            warnings.push(QualityIssue::InsufficientCandles {
                minimum: minimum_candles,
                found: self.candles.len(),
            });
        }

        let expected_gap = expected_timeframe.duration();
        let mut seen_timestamps: HashSet<DateTime<Utc>> =
            HashSet::with_capacity(self.candles.len());
        let last_index = self.candles.len() - 1;

        for (i, candle) in self.candles.iter().enumerate() {
            let mut candle_ok = true;

            if candle.symbol() != expected_symbol {
                mismatched += 1;
                candle_ok = false;
                warnings.push(QualityIssue::SymbolMismatch {
                    expected: expected_symbol.clone(),
                    found: candle.symbol().clone(),
                });
            }
            if candle.timeframe() != expected_timeframe {
                mismatched += 1;
                candle_ok = false;
                warnings.push(QualityIssue::TimeframeMismatch {
                    expected: expected_timeframe,
                    found: candle.timeframe(),
                });
            }
            if !seen_timestamps.insert(candle.open_time().value()) {
                duplicate_candles += 1;
                candle_ok = false;
                warnings.push(QualityIssue::DuplicateTimestamp {
                    at: candle.open_time(),
                });
            }
            if i > 0 {
                #[allow(clippy::indexing_slicing)]
                let previous = &self.candles[i - 1];
                if candle.open_time().value() <= previous.open_time().value() {
                    out_of_order_candles += 1;
                    candle_ok = false;
                    warnings.push(QualityIssue::OutOfOrder {
                        at: candle.open_time(),
                    });
                } else {
                    let actual_gap = candle.open_time().value() - previous.open_time().value();
                    if actual_gap > expected_gap {
                        gap_count += 1;
                        warnings.push(QualityIssue::GapDetected {
                            after: previous.open_time(),
                            expected: expected_gap,
                            actual: actual_gap,
                        });
                    }
                }
            }
            if !candle.is_closed() && i != last_index {
                incomplete_candles += 1;
                candle_ok = false;
                warnings.push(QualityIssue::UnclosedCandle {
                    at: candle.open_time(),
                });
            }

            let _ = candle_ok; // tracked via the counters above, not returned per-candle
        }

        let stale_candles = {
            let last = self.last();
            let age = now.value() - last.close_time().value();
            if age > max_staleness {
                warnings.push(QualityIssue::StaleData {
                    last_close: last.close_time(),
                    age,
                });
                1
            } else {
                0
            }
        };

        let total = self.candles.len();
        let problematic =
            duplicate_candles + out_of_order_candles + incomplete_candles + mismatched;
        let valid_candles = total.saturating_sub(problematic);

        let quality_score = checked_div(Decimal::from(valid_candles), Decimal::from(total))
            .map(Percentage::new)
            .unwrap_or_else(Percentage::zero);

        MarketDataQualityReport {
            total_candles: total,
            valid_candles,
            duplicate_candles,
            gap_count,
            out_of_order_candles,
            stale_candles,
            incomplete_candles,
            quality_score,
            warnings,
        }
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;

    use super::*;
    use crate::domain::shared::{Price, Quantity};

    fn candle_at(minute: i64, symbol: &str, timeframe: Timeframe, closed: bool) -> Candle {
        let open_time = Timestamp::new(DateTime::from_timestamp(minute * 60, 0).unwrap());
        let close_time = Timestamp::new(DateTime::from_timestamp((minute + 1) * 60, 0).unwrap());
        Candle::new(
            Symbol::new(symbol).unwrap(),
            timeframe,
            open_time,
            close_time,
            Price::new(dec!(100)).unwrap(),
            Price::new(dec!(110)).unwrap(),
            Price::new(dec!(95)).unwrap(),
            Price::new(dec!(105)).unwrap(),
            Quantity::new(dec!(10)).unwrap(),
            closed,
        )
        .unwrap()
    }

    #[test]
    fn rejects_empty_construction() {
        assert!(CandleSeries::new(vec![]).is_err());
    }

    #[test]
    fn up_to_never_reveals_future_candles() {
        let series = CandleSeries::new(
            (0..5)
                .map(|i| candle_at(i, "BTCUSDT", Timeframe::M1, true))
                .collect(),
        )
        .unwrap();
        assert_eq!(series.up_to(2).len(), 3);
        assert_eq!(series.up_to(100).len(), 5); // clamped, never panics
    }

    #[test]
    fn clean_series_has_perfect_quality_score() {
        let series = CandleSeries::new(
            (0..10)
                .map(|i| candle_at(i, "BTCUSDT", Timeframe::M1, true))
                .collect(),
        )
        .unwrap();
        let now = Timestamp::new(DateTime::from_timestamp(9 * 60 + 60, 0).unwrap());
        let report = series.validate(
            &Symbol::new("BTCUSDT").unwrap(),
            Timeframe::M1,
            now,
            Duration::minutes(5),
            5,
        );
        assert_eq!(report.duplicate_candles, 0);
        assert_eq!(report.out_of_order_candles, 0);
        assert_eq!(report.gap_count, 0);
        assert_eq!(report.quality_score, Percentage::new(dec!(1)));
        assert!(report.warnings.is_empty());
    }

    #[test]
    fn detects_gap() {
        let mut candles: Vec<Candle> = (0..3)
            .map(|i| candle_at(i, "BTCUSDT", Timeframe::M1, true))
            .collect();
        candles.push(candle_at(10, "BTCUSDT", Timeframe::M1, true)); // big jump -> gap
        let series = CandleSeries::new(candles).unwrap();
        let now = Timestamp::new(DateTime::from_timestamp(11 * 60, 0).unwrap());
        let report = series.validate(
            &Symbol::new("BTCUSDT").unwrap(),
            Timeframe::M1,
            now,
            Duration::minutes(60),
            1,
        );
        assert_eq!(report.gap_count, 1);
    }

    #[test]
    fn detects_duplicate_timestamp() {
        let mut candles: Vec<Candle> = (0..3)
            .map(|i| candle_at(i, "BTCUSDT", Timeframe::M1, true))
            .collect();
        candles.push(candle_at(2, "BTCUSDT", Timeframe::M1, true)); // duplicate of index 2
        let series = CandleSeries::new(candles).unwrap();
        let now = Timestamp::new(DateTime::from_timestamp(4 * 60, 0).unwrap());
        let report = series.validate(
            &Symbol::new("BTCUSDT").unwrap(),
            Timeframe::M1,
            now,
            Duration::minutes(60),
            1,
        );
        assert_eq!(report.duplicate_candles, 1);
    }

    #[test]
    fn detects_symbol_mismatch() {
        let mut candles: Vec<Candle> = (0..3)
            .map(|i| candle_at(i, "BTCUSDT", Timeframe::M1, true))
            .collect();
        candles.push(candle_at(3, "ETHUSDT", Timeframe::M1, true));
        let series = CandleSeries::new(candles).unwrap();
        let now = Timestamp::new(DateTime::from_timestamp(5 * 60, 0).unwrap());
        let report = series.validate(
            &Symbol::new("BTCUSDT").unwrap(),
            Timeframe::M1,
            now,
            Duration::minutes(60),
            1,
        );
        assert_eq!(
            report
                .warnings
                .iter()
                .filter(|w| matches!(w, QualityIssue::SymbolMismatch { .. }))
                .count(),
            1
        );
    }

    #[test]
    fn flags_staleness() {
        let series = CandleSeries::new(
            (0..3)
                .map(|i| candle_at(i, "BTCUSDT", Timeframe::M1, true))
                .collect(),
        )
        .unwrap();
        let far_future = Timestamp::new(DateTime::from_timestamp(1_000_000, 0).unwrap());
        let report = series.validate(
            &Symbol::new("BTCUSDT").unwrap(),
            Timeframe::M1,
            far_future,
            Duration::minutes(5),
            1,
        );
        assert_eq!(report.stale_candles, 1);
    }

    #[test]
    fn unclosed_non_last_candle_counts_as_incomplete() {
        let mut candles: Vec<Candle> = (0..3)
            .map(|i| candle_at(i, "BTCUSDT", Timeframe::M1, true))
            .collect();
        candles[1] = candle_at(1, "BTCUSDT", Timeframe::M1, false);
        let series = CandleSeries::new(candles).unwrap();
        let now = Timestamp::new(DateTime::from_timestamp(4 * 60, 0).unwrap());
        let report = series.validate(
            &Symbol::new("BTCUSDT").unwrap(),
            Timeframe::M1,
            now,
            Duration::minutes(60),
            1,
        );
        assert_eq!(report.incomplete_candles, 1);
    }
}
