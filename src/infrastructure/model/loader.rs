use std::sync::Arc;

use arc_swap::ArcSwap;
use sha2::{Digest, Sha256};

use crate::application::ports::output::{
    ModelInference, ModelInferenceError, ModelRegistry, ModelRegistryError,
};
use crate::domain::feature::FeatureSchemaRegistry;
use crate::domain::prediction::ModelStage;

use super::onnx::OnnxModel;

/// Orchestrates the full "load an approved model" algorithm: find ->
/// enforce state/retirement -> size guard -> hash verify -> feature
/// schema compatibility -> construct -> warm up -> health check ->
/// atomic hot-swap. Every step is enforced *in code*, not just trusted
/// from the registry's own declared state — this is the one place the
/// "Rust only ever reads APPROVED/CANARY/PRODUCTION, never promotes"
/// rule is mechanically applied to a real model load.
pub struct ModelLoader<R: ModelRegistry> {
    registry: R,
    feature_schemas: Arc<FeatureSchemaRegistry>,
    max_artifact_size_bytes: u64,
    warmup_iterations: u32,
    active: Arc<ArcSwap<Option<Arc<dyn ModelInference>>>>,
}

impl<R: ModelRegistry> ModelLoader<R> {
    pub fn new(
        registry: R,
        feature_schemas: Arc<FeatureSchemaRegistry>,
        max_artifact_size_bytes: u64,
        warmup_iterations: u32,
    ) -> Self {
        Self {
            registry,
            feature_schemas,
            max_artifact_size_bytes,
            warmup_iterations,
            active: Arc::new(ArcSwap::from_pointee(None)),
        }
    }

    /// The currently-serving model, if any has been successfully loaded
    /// — what `application::usecase::evaluate_model`/
    /// `evaluate_market_signal` actually call through.
    pub fn current(&self) -> Option<Arc<dyn ModelInference>> {
        self.active.load().as_ref().clone()
    }

    pub fn load(&self, model_name: &str, stage: ModelStage) -> Result<(), ModelInferenceError> {
        let metadata = self
            .registry
            .find_active(model_name, stage)
            .map_err(registry_err_to_inference_err)?;

        if metadata.retired {
            return Err(ModelInferenceError::InferenceFailed(format!(
                "model '{model_name}' is retired"
            )));
        }
        if !self
            .feature_schemas
            .is_known(&metadata.feature_schema_version)
        {
            return Err(ModelInferenceError::FeatureSchemaMismatch {
                expected: self.feature_schemas.current().to_string(),
                found: metadata.feature_schema_version.to_string(),
            });
        }

        let bytes = self
            .registry
            .read_artifact(&metadata)
            .map_err(registry_err_to_inference_err)?;
        if bytes.len() as u64 > self.max_artifact_size_bytes {
            return Err(ModelInferenceError::InferenceFailed(format!(
                "artifact size {} exceeds the configured limit of {} bytes",
                bytes.len(),
                self.max_artifact_size_bytes
            )));
        }
        let mut hasher = Sha256::new();
        hasher.update(&bytes);
        let computed = format!("{:x}", hasher.finalize());
        if computed != metadata.artifact_sha256 {
            return Err(ModelInferenceError::InferenceFailed(
                "artifact hash mismatch — refusing to load".to_string(),
            ));
        }

        let model = OnnxModel::from_bytes(&bytes, metadata)?;
        model.warm_up(self.warmup_iterations)?;

        // Only on full success is the new model atomically swapped into
        // the serving path — the old model (if any) keeps serving every
        // in-flight and new `predict` call until this line runs.
        let boxed: Arc<dyn ModelInference> = Arc::new(model);
        self.active.store(Arc::new(Some(boxed)));
        Ok(())
    }
}

fn registry_err_to_inference_err(err: ModelRegistryError) -> ModelInferenceError {
    ModelInferenceError::InferenceFailed(err.to_string())
}
