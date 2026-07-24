use sha2::{Digest, Sha256};

use crate::domain::market::{MarketDataQualityReport, Symbol, Timeframe};
use crate::domain::shared::{FeatureSetId, Timestamp};

use super::feature::Feature;
use super::feature_version::FeatureVersion;

/// An immutable, hashable bundle of computed features for one
/// observation. Training and production both consume the *same*
/// `FeatureSet` shape, produced by the *same* calculation core
/// (`domain::services::feature_calculator`) whether it came from
/// `OnlineFeaturePipeline` or `HistoricalFeaturePipeline` — the
/// online/historical equivalence property test asserts the two produce
/// hash-identical sets for the same input.
#[derive(Debug, Clone)]
pub struct FeatureSet {
    pub feature_set_id: FeatureSetId,
    pub schema_version: FeatureVersion,
    pub symbol: Symbol,
    pub timeframe: Timeframe,
    pub observation_timestamp: Timestamp,
    pub calculation_timestamp: Timestamp,
    pub features: Vec<Feature>,
    pub quality: MarketDataQualityReport,
    pub source_data_version: String,
}

impl FeatureSet {
    /// A SHA-256 hash over a canonical (sorted-by-`FeatureName`)
    /// serialization of `features` plus `symbol`/`timeframe`/
    /// `observation_timestamp`/`schema_version` — deliberately excludes
    /// `feature_set_id` and `calculation_timestamp` (both vary run to
    /// run for otherwise-identical input, and including them would
    /// defeat the whole point of a determinism check). Insertion order
    /// of `features` does not affect the result.
    pub fn deterministic_hash(&self) -> String {
        let mut sorted: Vec<&Feature> = self.features.iter().collect();
        sorted.sort_by_key(|f| f.name);

        let mut hasher = Sha256::new();
        hasher.update(self.symbol.as_str().as_bytes());
        hasher.update(self.timeframe.as_str().as_bytes());
        hasher.update(self.schema_version.as_str().as_bytes());
        hasher.update(
            self.observation_timestamp
                .value()
                .timestamp_nanos_opt()
                .unwrap_or_default()
                .to_le_bytes(),
        );
        for feature in sorted {
            hasher.update(feature.name.as_str().as_bytes());
            match &feature.value {
                Some(v) => hasher.update(v.canonical_string().as_bytes()),
                None => hasher.update(b"<null>"),
            }
        }
        format!("{:x}", hasher.finalize())
    }
}

#[cfg(test)]
mod tests {
    use crate::domain::feature::{FeatureName, FeatureValue};
    use crate::domain::shared::Id;

    use super::*;

    fn quality() -> MarketDataQualityReport {
        MarketDataQualityReport {
            total_candles: 1,
            valid_candles: 1,
            duplicate_candles: 0,
            gap_count: 0,
            out_of_order_candles: 0,
            stale_candles: 0,
            incomplete_candles: 0,
            quality_score: crate::domain::shared::Percentage::new(rust_decimal::Decimal::ONE),
            warnings: Vec::new(),
        }
    }

    fn base_set(features: Vec<Feature>) -> FeatureSet {
        FeatureSet {
            feature_set_id: Id::generate(),
            schema_version: FeatureVersion::new("v1").unwrap(),
            symbol: Symbol::new("BTCUSDT").unwrap(),
            timeframe: Timeframe::M1,
            observation_timestamp: Timestamp::now(),
            calculation_timestamp: Timestamp::now(),
            features,
            quality: quality(),
            source_data_version: "src-1".to_string(),
        }
    }

    #[test]
    fn hash_is_independent_of_feature_insertion_order() {
        let a = base_set(vec![
            Feature::present(
                FeatureName::Rsi14,
                FeatureValue::Numeric(rust_decimal::Decimal::from(50)),
            ),
            Feature::present(
                FeatureName::Atr14,
                FeatureValue::Numeric(rust_decimal::Decimal::from(2)),
            ),
        ]);
        let mut b = a.clone();
        b.features.reverse();
        assert_eq!(a.deterministic_hash(), b.deterministic_hash());
    }

    #[test]
    fn hash_changes_when_a_value_changes() {
        let a = base_set(vec![Feature::present(
            FeatureName::Rsi14,
            FeatureValue::Numeric(rust_decimal::Decimal::from(50)),
        )]);
        let b = base_set(vec![Feature::present(
            FeatureName::Rsi14,
            FeatureValue::Numeric(rust_decimal::Decimal::from(51)),
        )]);
        assert_ne!(a.deterministic_hash(), b.deterministic_hash());
    }

    #[test]
    fn missing_and_present_hash_differently() {
        let present = base_set(vec![Feature::present(
            FeatureName::Rsi14,
            FeatureValue::Numeric(rust_decimal::Decimal::ZERO),
        )]);
        let missing = base_set(vec![Feature::missing(FeatureName::Rsi14)]);
        assert_ne!(present.deterministic_hash(), missing.deterministic_hash());
    }
}
