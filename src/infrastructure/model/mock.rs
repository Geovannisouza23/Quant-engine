use chrono::Duration;
use rust_decimal::Decimal;

use crate::application::ports::output::{ModelInference, ModelInferenceError};
use crate::domain::feature::FeatureSet;
use crate::domain::prediction::{
    ModelMetadata, ModelName, ModelPrediction, ModelStage, ModelVersion, PredictionConfidence,
    PredictionTarget,
};
use crate::domain::shared::Timestamp;

/// Deterministic, canned-output provider for tests/integration —
/// derives its "prediction" from the input `FeatureSet`'s own
/// deterministic hash (via a cheap byte-sum, not a cryptographic
/// property, just enough to vary output predictably with input) rather
/// than a fixed constant, so tests can assert "different input ->
/// different (but still deterministic) output" without needing real
/// ONNX Runtime in the loop.
pub struct InMemoryTestModel {
    metadata: ModelMetadata,
}

impl InMemoryTestModel {
    pub fn new(
        name: &str,
        version: &str,
        feature_schema_version: crate::domain::feature::FeatureVersion,
    ) -> Result<Self, crate::domain::shared::DomainError> {
        Ok(Self {
            metadata: ModelMetadata {
                name: ModelName::new(name)?,
                version: ModelVersion::new(version)?,
                stage: ModelStage::Approved,
                feature_schema_version,
                artifact_sha256: "mock".to_string(),
                retired: false,
            },
        })
    }
}

impl ModelInference for InMemoryTestModel {
    fn metadata(&self) -> Result<ModelMetadata, ModelInferenceError> {
        Ok(self.metadata.clone())
    }

    fn predict(&self, features: &FeatureSet) -> Result<ModelPrediction, ModelInferenceError> {
        let hash_byte = features
            .deterministic_hash()
            .bytes()
            .map(u32::from)
            .sum::<u32>()
            % 100;
        let probability = Decimal::from(hash_byte) / Decimal::from(100);
        Ok(ModelPrediction {
            model_name: self.metadata.name.clone(),
            model_version: self.metadata.version.clone(),
            feature_schema_version: self.metadata.feature_schema_version.clone(),
            predicted_target: PredictionTarget::new("mock_target")
                .map_err(|e| ModelInferenceError::InferenceFailed(e.to_string()))?,
            success_probability: PredictionConfidence::new(probability)
                .map_err(|e| ModelInferenceError::InferenceFailed(e.to_string()))?,
            expected_return: Decimal::ZERO,
            stop_probability: PredictionConfidence::new(Decimal::ONE - probability)
                .map_err(|e| ModelInferenceError::InferenceFailed(e.to_string()))?,
            confidence: PredictionConfidence::new(probability)
                .map_err(|e| ModelInferenceError::InferenceFailed(e.to_string()))?,
            inference_timestamp: Timestamp::now(),
            inference_duration: Duration::zero(),
            warnings: Vec::new(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::feature::FeatureVersion;
    use crate::domain::market::{MarketDataQualityReport, Symbol, Timeframe};
    use crate::domain::shared::{Id, Percentage};

    fn sample_feature_set() -> FeatureSet {
        FeatureSet {
            feature_set_id: Id::generate(),
            schema_version: FeatureVersion::new("v1").unwrap(),
            symbol: Symbol::new("BTCUSDT").unwrap(),
            timeframe: Timeframe::M1,
            observation_timestamp: Timestamp::now(),
            calculation_timestamp: Timestamp::now(),
            features: Vec::new(),
            quality: MarketDataQualityReport {
                total_candles: 0,
                valid_candles: 0,
                duplicate_candles: 0,
                gap_count: 0,
                out_of_order_candles: 0,
                stale_candles: 0,
                incomplete_candles: 0,
                quality_score: Percentage::new(Decimal::ONE),
                warnings: Vec::new(),
            },
            source_data_version: "test".to_string(),
        }
    }

    #[test]
    fn predict_is_deterministic_for_the_same_input() {
        let model =
            InMemoryTestModel::new("mock", "1.0.0", FeatureVersion::new("v1").unwrap()).unwrap();
        let features = sample_feature_set();
        let a = model.predict(&features).unwrap();
        let b = model.predict(&features).unwrap();
        assert_eq!(a.success_probability, b.success_probability);
    }
}
