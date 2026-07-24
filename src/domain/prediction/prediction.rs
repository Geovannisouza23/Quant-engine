use chrono::Duration;
use rust_decimal::Decimal;

use crate::domain::feature::FeatureVersion;
use crate::domain::shared::Timestamp;

use super::model_name::ModelName;
use super::model_version::ModelVersion;
use super::prediction_confidence::PredictionConfidence;
use super::prediction_target::PredictionTarget;

/// A single model inference result. `expected_return` is a signed
/// `Decimal` (not bounded — it's a return estimate, not a probability),
/// everything else `*_probability`/`confidence` is a `PredictionConfidence`.
#[derive(Debug, Clone)]
pub struct ModelPrediction {
    pub model_name: ModelName,
    pub model_version: ModelVersion,
    pub feature_schema_version: FeatureVersion,
    pub predicted_target: PredictionTarget,
    pub success_probability: PredictionConfidence,
    pub expected_return: Decimal,
    pub stop_probability: PredictionConfidence,
    pub confidence: PredictionConfidence,
    pub inference_timestamp: Timestamp,
    pub inference_duration: Duration,
    pub warnings: Vec<String>,
}
