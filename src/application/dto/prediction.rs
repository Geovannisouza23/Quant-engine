use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::signal::FeatureEntryDto;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelPredictionDto {
    pub model_name: String,
    pub model_version: String,
    pub feature_schema_version: String,
    pub predicted_target: String,
    pub success_probability: String,
    pub expected_return: String,
    pub stop_probability: String,
    pub confidence: String,
    pub inference_timestamp: DateTime<Utc>,
    pub inference_duration_ms: u64,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluateModelRequestDto {
    pub request_id: String,
    pub model_name: String,
    pub model_version: Option<String>,
    pub features: Vec<FeatureEntryDto>,
    pub feature_schema_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluateModelResponseDto {
    pub prediction: ModelPredictionDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetModelMetadataRequestDto {
    pub model_name: String,
    pub model_version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetModelMetadataResponseDto {
    pub model_name: String,
    pub model_version: String,
    pub state: String,
    pub feature_schema_version: String,
    pub artifact_sha256: String,
    pub approved_at: Option<DateTime<Utc>>,
    pub retired: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReloadApprovedModelRequestDto {
    pub model_name: String,
    pub stage: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReloadApprovedModelResponseDto {
    pub reloaded: bool,
    pub model_version: String,
    pub message: String,
}
