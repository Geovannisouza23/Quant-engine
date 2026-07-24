use crate::domain::market::{MarketDataQualityReport, Symbol, Timeframe};
use crate::domain::services::{RegimeDetector, feature_calculator};
use crate::domain::shared::{FeatureSetId, Timestamp};

use super::feature_context::FeatureContext;
use super::feature_pipeline::{FeatureError, FeaturePipeline};
use super::feature_set::FeatureSet;
use super::feature_version::FeatureVersion;

/// Low-latency, single-observation path — called synchronously from the
/// `EvaluateSignal`/`CalculateFeatures` realtime gRPC handlers. Computes
/// only what a single observation needs, no batching, no parallelism.
/// Delegates to the exact same `feature_calculator` functions
/// `HistoricalFeaturePipeline` uses, which is what the online/historical
/// equivalence property test relies on.
pub struct OnlineFeaturePipeline<'a> {
    pub symbol: &'a Symbol,
    pub timeframe: Timeframe,
    pub schema_version: FeatureVersion,
    pub regime_detector: &'a dyn RegimeDetector,
    pub minimum_candles: usize,
}

impl FeaturePipeline for OnlineFeaturePipeline<'_> {
    fn compute(&self, ctx: &FeatureContext) -> Result<FeatureSet, FeatureError> {
        if ctx.candles.len() < self.minimum_candles {
            return Err(FeatureError::InsufficientData {
                minimum: self.minimum_candles,
                found: ctx.candles.len(),
            });
        }
        Ok(self.compute_at(ctx, crate::domain::shared::Id::generate(), Timestamp::now()))
    }
}

impl<'a> OnlineFeaturePipeline<'a> {
    /// The deterministic core, taking `feature_set_id`/`calculation_timestamp`
    /// explicitly — used directly by callers (the application layer) that
    /// already source these from `Clock`/`IdentifierGenerator` output
    /// ports, and by tests that need reproducible output.
    pub fn compute_at(
        &self,
        ctx: &FeatureContext,
        feature_set_id: FeatureSetId,
        calculation_timestamp: Timestamp,
    ) -> FeatureSet {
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
        feature_calculator::calculate_feature_set(
            ctx,
            self.symbol,
            self.timeframe,
            self.schema_version.clone(),
            self.regime_detector,
            quality,
            feature_set_id,
            calculation_timestamp,
        )
    }
}
