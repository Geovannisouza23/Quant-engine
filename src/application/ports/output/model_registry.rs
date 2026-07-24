use thiserror::Error;

use crate::domain::prediction::{ModelMetadata, ModelStage};

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ModelRegistryError {
    #[error("no model named '{name}' is currently in stage {stage:?}")]
    NoActiveModel { name: String, stage: ModelStage },
    #[error("model '{name}' version '{version}' not found")]
    VersionNotFound { name: String, version: String },
    #[error("model artifact exceeds the configured size limit: {size} > {limit} bytes")]
    ArtifactTooLarge { size: u64, limit: u64 },
    #[error("model artifact hash mismatch: expected {expected}, computed {computed}")]
    HashMismatch { expected: String, computed: String },
    #[error("model registry backend error: {0}")]
    Backend(String),
}

/// "Where does a model's metadata and artifact bytes come from" —
/// deliberately separate from `ModelInference` ("how do we run inference
/// once loaded", see `model_inference.rs`), so the same loader
/// orchestration and ONNX session code work unchanged the day a real
/// external Model Registry service replaces
/// `infrastructure::model::registry`'s local-filesystem MVP adapter.
///
/// This port only ever *reads*. Nothing in this crate writes registry
/// state — promotion between `APPROVED`/`CANARY`/`PRODUCTION` (and
/// everything before `APPROVED` in the full lifecycle) is entirely
/// external.
pub trait ModelRegistry: Send + Sync {
    fn find_active(
        &self,
        model_name: &str,
        stage: ModelStage,
    ) -> Result<ModelMetadata, ModelRegistryError>;
    fn read_artifact(&self, metadata: &ModelMetadata) -> Result<Vec<u8>, ModelRegistryError>;
    fn list_versions(&self, model_name: &str) -> Result<Vec<ModelMetadata>, ModelRegistryError>;
}
