use crate::domain::market::{CandleSeries, MarketDataQualityReport, Symbol, Timeframe};
use crate::domain::services::{RegimeDetector, feature_calculator};
use crate::domain::shared::{FeatureSetId, Timestamp};

use super::feature_context::FeatureContext;
use super::feature_pipeline::{FeatureError, FeaturePipeline};
use super::feature_set::FeatureSet;
use super::feature_version::FeatureVersion;

/// Batch path over a full historical `CandleSeries`, producing one
/// `FeatureSet` per observation index from `minimum_candles - 1` onward.
/// Calls the exact same `feature_calculator` functions
/// `OnlineFeaturePipeline` does — this identical delegation is what the
/// online/historical equivalence property test verifies.
///
/// This type itself is sequential — genuinely "controlled parallelism"
/// (splitting the index range across a worker pool) is an
/// `infrastructure`/`application` concern (via the `TaskExecutor` output
/// port), not something `domain` can do without a Tokio/thread-pool
/// dependency it isn't allowed to have. `infrastructure::...::quant_feature_worker`
/// is expected to chunk `compute_range` calls across threads, each chunk
/// still calling this same deterministic per-index logic.
pub struct HistoricalFeaturePipeline<'a> {
    pub symbol: &'a Symbol,
    pub timeframe: Timeframe,
    pub schema_version: FeatureVersion,
    pub regime_detector: &'a dyn RegimeDetector,
    pub minimum_candles: usize,
}

impl FeaturePipeline for HistoricalFeaturePipeline<'_> {
    fn compute(&self, ctx: &FeatureContext) -> Result<FeatureSet, FeatureError> {
        if ctx.candles.len() < self.minimum_candles {
            return Err(FeatureError::InsufficientData {
                minimum: self.minimum_candles,
                found: ctx.candles.len(),
            });
        }
        let quality = MarketDataQualityReport {
            total_candles: ctx.candles.len(),
            valid_candles: ctx.candles.len(),
            duplicate_candles: 0,
            gap_count: 0,
            out_of_order_candles: 0,
            stale_candles: 0,
            incomplete_candles: 0,
            quality_score: crate::domain::shared::Percentage::new(rust_decimal::Decimal::ONE),
            warnings: Vec::new(),
        };
        Ok(feature_calculator::calculate_feature_set(
            ctx,
            self.symbol,
            self.timeframe,
            self.schema_version.clone(),
            self.regime_detector,
            quality,
            crate::domain::shared::Id::generate(),
            Timestamp::now(),
        ))
    }
}

impl<'a> HistoricalFeaturePipeline<'a> {
    /// Produces one `FeatureSet` per index in `range`, each built from
    /// `series.up_to(index)` — never any candle beyond `index`.
    /// `feature_set_id_for`/`now` are injected so callers with a real
    /// `IdentifierGenerator`/`Clock` (or a deterministic test double) can
    /// control both; `range` is expected to already exclude indices below
    /// `minimum_candles`.
    pub fn compute_range(
        &self,
        series: &CandleSeries,
        range: std::ops::Range<usize>,
        feature_set_id_for: impl Fn(usize) -> FeatureSetId,
        now: Timestamp,
    ) -> Vec<FeatureSet> {
        range
            .filter(|&i| i + 1 >= self.minimum_candles)
            .map(|i| {
                let ctx = FeatureContext {
                    candles: series.up_to(i),
                    order_book: None,
                    funding: None,
                    open_interest: None,
                    previous_open_interest: None,
                    news: None,
                    strategy_evaluation: None,
                };
                let quality = MarketDataQualityReport {
                    total_candles: ctx.candles.len(),
                    valid_candles: ctx.candles.len(),
                    duplicate_candles: 0,
                    gap_count: 0,
                    out_of_order_candles: 0,
                    stale_candles: 0,
                    incomplete_candles: 0,
                    quality_score: crate::domain::shared::Percentage::new(
                        rust_decimal::Decimal::ONE,
                    ),
                    warnings: Vec::new(),
                };
                feature_calculator::calculate_feature_set(
                    &ctx,
                    self.symbol,
                    self.timeframe,
                    self.schema_version.clone(),
                    self.regime_detector,
                    quality,
                    feature_set_id_for(i),
                    now,
                )
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;

    use super::*;
    use crate::domain::feature::online_features::OnlineFeaturePipeline;
    use crate::domain::market::Candle;
    use crate::domain::services::DefaultRegimeDetector;
    use crate::domain::shared::{Id, Price, Quantity};

    fn candle(minute: i64, close: rust_decimal::Decimal) -> Candle {
        let open_time = Timestamp::new(chrono::DateTime::from_timestamp(minute * 60, 0).unwrap());
        let close_time =
            Timestamp::new(chrono::DateTime::from_timestamp((minute + 1) * 60, 0).unwrap());
        Candle::new(
            Symbol::new("BTCUSDT").unwrap(),
            Timeframe::M1,
            open_time,
            close_time,
            Price::new(close).unwrap(),
            Price::new(close + dec!(2)).unwrap(),
            Price::new((close - dec!(2)).max(dec!(0.01))).unwrap(),
            Price::new(close).unwrap(),
            Quantity::new(dec!(10)).unwrap(),
            true,
        )
        .unwrap()
    }

    /// Online/historical equivalence: the same observation must hash
    /// identically whether produced by the realtime path or the batch
    /// path — both funnel through `feature_calculator` identically.
    #[test]
    fn online_and_historical_produce_hash_identical_feature_sets() {
        let candles: Vec<Candle> = (0..260)
            .map(|i| candle(i, dec!(100) + rust_decimal::Decimal::from(i)))
            .collect();
        let series = CandleSeries::new(candles.clone()).unwrap();
        let symbol = Symbol::new("BTCUSDT").unwrap();
        let detector = DefaultRegimeDetector::default();
        let schema = FeatureVersion::new("v1").unwrap();
        let id = Id::generate();
        let now = Timestamp::now();

        let last_index = candles.len() - 1;
        let historical = HistoricalFeaturePipeline {
            symbol: &symbol,
            timeframe: Timeframe::M1,
            schema_version: schema.clone(),
            regime_detector: &detector,
            minimum_candles: 1,
        };
        let historical_sets =
            historical.compute_range(&series, last_index..last_index + 1, |_| id, now);

        let online = OnlineFeaturePipeline {
            symbol: &symbol,
            timeframe: Timeframe::M1,
            schema_version: schema,
            regime_detector: &detector,
            minimum_candles: 1,
        };
        let online_ctx = FeatureContext {
            candles: series.up_to(last_index),
            order_book: None,
            funding: None,
            open_interest: None,
            previous_open_interest: None,
            news: None,
            strategy_evaluation: None,
        };
        let online_set = online.compute_at(&online_ctx, id, now);

        assert_eq!(historical_sets.len(), 1);
        assert_eq!(
            historical_sets[0].deterministic_hash(),
            online_set.deterministic_hash()
        );
    }
}
