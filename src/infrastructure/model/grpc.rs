use std::collections::HashMap;

use tokio::runtime::Handle;
use tonic::transport::Channel;

use crate::application::ports::output::{ModelInference, ModelInferenceError};
use crate::contracts::grpc::quant::v1::model_inference_service_client::ModelInferenceServiceClient;
use crate::contracts::grpc::quant::v1::{PredictRequest, PredictResponse};
use crate::domain::feature::{FeatureSet, FeatureValue};
use crate::domain::prediction::{
    ModelMetadata, ModelPrediction, PredictionConfidence, PredictionTarget,
};
use crate::domain::shared::{Timestamp, parse_decimal_str};

/// Calls out to an *external* model-serving system over gRPC (contract:
/// `proto/quant/v1/model_inference.proto` — deliberately separate from
/// `QuantEngineService`, which is what the Trading Core calls *into*
/// this crate). `predict` is still a **synchronous** method, per
/// `ModelInference`'s uniform contract: internally it uses
/// `Handle::current().block_on(...)` to drive the async gRPC call — safe
/// only because, per the crate-wide rule documented on
/// `ModelInference`, every call to `predict` (all four providers) is
/// routed through `TaskExecutor::run_blocking` by the calling use case,
/// so this always executes on a dedicated blocking-pool thread, never a
/// reactor worker (blocking a reactor worker on `block_on` would be a
/// deadlock/starvation hazard; blocking a `spawn_blocking` thread is
/// exactly what that thread pool exists for).
pub struct RemoteGrpcModel {
    channel: Channel,
    metadata: ModelMetadata,
}

impl RemoteGrpcModel {
    pub async fn connect(
        endpoint: &str,
        metadata: ModelMetadata,
    ) -> Result<Self, ModelInferenceError> {
        let channel = Channel::from_shared(endpoint.to_string())
            .map_err(|err| ModelInferenceError::InferenceFailed(err.to_string()))?
            .connect()
            .await
            .map_err(|err| ModelInferenceError::InferenceFailed(err.to_string()))?;
        Ok(Self { channel, metadata })
    }

    async fn call(&self, features: &FeatureSet) -> Result<PredictResponse, ModelInferenceError> {
        let mut client = ModelInferenceServiceClient::new(self.channel.clone());
        let feature_map: HashMap<String, String> = features
            .features
            .iter()
            .filter_map(|f| {
                f.value
                    .as_ref()
                    .map(|v| (f.name.to_string(), feature_value_to_string(v)))
            })
            .collect();
        let request = PredictRequest {
            model_name: self.metadata.name.to_string(),
            model_version: self.metadata.version.to_string(),
            features: feature_map,
        };
        let response = client
            .predict(request)
            .await
            .map_err(|status| ModelInferenceError::InferenceFailed(status.to_string()))?;
        Ok(response.into_inner())
    }
}

fn feature_value_to_string(value: &FeatureValue) -> String {
    match value {
        FeatureValue::Numeric(d) => d.normalize().to_string(),
        FeatureValue::Categorical(s) => s.clone(),
        FeatureValue::Bool(b) => b.to_string(),
    }
}

impl ModelInference for RemoteGrpcModel {
    fn metadata(&self) -> Result<ModelMetadata, ModelInferenceError> {
        Ok(self.metadata.clone())
    }

    fn predict(&self, features: &FeatureSet) -> Result<ModelPrediction, ModelInferenceError> {
        let started = std::time::Instant::now();
        let handle = Handle::try_current().map_err(|_| {
            ModelInferenceError::InferenceFailed(
                "no Tokio runtime available to drive the remote inference call".to_string(),
            )
        })?;
        let response = handle.block_on(self.call(features))?;

        let success_probability = PredictionConfidence::new(
            parse_decimal_str(&response.success_probability)
                .map_err(|e| ModelInferenceError::InferenceFailed(e.to_string()))?,
        )
        .map_err(|e| ModelInferenceError::InferenceFailed(e.to_string()))?;
        let stop_probability = PredictionConfidence::new(
            parse_decimal_str(&response.stop_probability)
                .map_err(|e| ModelInferenceError::InferenceFailed(e.to_string()))?,
        )
        .map_err(|e| ModelInferenceError::InferenceFailed(e.to_string()))?;
        let confidence = PredictionConfidence::new(
            parse_decimal_str(&response.confidence)
                .map_err(|e| ModelInferenceError::InferenceFailed(e.to_string()))?,
        )
        .map_err(|e| ModelInferenceError::InferenceFailed(e.to_string()))?;

        Ok(ModelPrediction {
            model_name: self.metadata.name.clone(),
            model_version: self.metadata.version.clone(),
            feature_schema_version: self.metadata.feature_schema_version.clone(),
            predicted_target: PredictionTarget::new(&response.predicted_target)
                .map_err(|e| ModelInferenceError::InferenceFailed(e.to_string()))?,
            success_probability,
            expected_return: parse_decimal_str(&response.expected_return)
                .map_err(|e| ModelInferenceError::InferenceFailed(e.to_string()))?,
            stop_probability,
            confidence,
            inference_timestamp: Timestamp::now(),
            inference_duration: chrono::Duration::milliseconds(started.elapsed().as_millis() as i64),
            warnings: response.warnings,
        })
    }
}
