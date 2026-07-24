use thiserror::Error;

use crate::domain::feature::FeatureSet;
use crate::domain::prediction::{ModelMetadata, ModelPrediction};

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ModelInferenceError {
    #[error("model is disabled")]
    Disabled,
    #[error("feature schema mismatch: model expects {expected}, got {found}")]
    FeatureSchemaMismatch { expected: String, found: String },
    #[error("inference failed: {0}")]
    InferenceFailed(String),
    #[error("inference timed out after {0}ms")]
    Timeout(u64),
}

/// "How do we run inference once a model is loaded" — see
/// `model_registry.rs` for "where the model comes from." Deliberately
/// **synchronous**: the only provider that is inherently async
/// (`RemoteGrpcModel`) still implements this exact signature, calling
/// its gRPC client via `Handle::current().block_on(...)` — safe only
/// because every call to `predict` (all four providers, uniformly) is
/// routed through `TaskExecutor::run_blocking` by the calling use case,
/// never invoked directly on a reactor thread.
///
/// Implementations: `infrastructure::model::{disabled,mock,onnx,grpc}`.
pub trait ModelInference: Send + Sync {
    fn metadata(&self) -> Result<ModelMetadata, ModelInferenceError>;
    fn predict(&self, features: &FeatureSet) -> Result<ModelPrediction, ModelInferenceError>;
}
