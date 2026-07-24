use crate::application::dto::{GetModelMetadataResponseDto, ModelPredictionDto};
use crate::domain::prediction::{ModelMetadata, ModelPrediction, ModelStage};

pub fn model_prediction_to_dto(prediction: &ModelPrediction) -> ModelPredictionDto {
    ModelPredictionDto {
        model_name: prediction.model_name.to_string(),
        model_version: prediction.model_version.to_string(),
        feature_schema_version: prediction.feature_schema_version.to_string(),
        predicted_target: prediction.predicted_target.to_string(),
        success_probability: prediction.success_probability.to_string(),
        expected_return: prediction.expected_return.normalize().to_string(),
        stop_probability: prediction.stop_probability.to_string(),
        confidence: prediction.confidence.to_string(),
        inference_timestamp: prediction.inference_timestamp.value(),
        inference_duration_ms: prediction.inference_duration.num_milliseconds().max(0) as u64,
        warnings: prediction.warnings.clone(),
    }
}

fn stage_to_str(stage: ModelStage) -> &'static str {
    stage.as_str()
}

pub fn model_metadata_to_dto(metadata: &ModelMetadata) -> GetModelMetadataResponseDto {
    GetModelMetadataResponseDto {
        model_name: metadata.name.to_string(),
        model_version: metadata.version.to_string(),
        state: stage_to_str(metadata.stage).to_string(),
        feature_schema_version: metadata.feature_schema_version.to_string(),
        artifact_sha256: metadata.artifact_sha256.clone(),
        approved_at: None,
        retired: metadata.retired,
    }
}
