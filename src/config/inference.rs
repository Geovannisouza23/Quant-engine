use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum InferenceFailurePolicy {
    FailOpenToDeterministic,
    FailClosedToHold,
    ReturnDegradedResult,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct InferenceConfig {
    pub provider: InferenceProvider,
    pub model_registry_root: String,
    pub model_max_artifact_size_bytes: u64,
    pub warmup_iterations: u32,
    pub failure_policy: InferenceFailurePolicy,
    pub remote_grpc_endpoint: Option<String>,
    pub inference_timeout_ms: u64,
    /// Which model `providers::build_model_inference` loads at startup
    /// for the `onnx`/`remote_grpc` providers — unused for
    /// `disabled`/`mock`. `default_model_stage` is one of
    /// `"APPROVED" | "CANARY" | "PRODUCTION"`.
    pub default_model_name: String,
    pub default_model_version: String,
    pub default_model_stage: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InferenceProvider {
    Disabled,
    Mock,
    Onnx,
    RemoteGrpc,
}

impl Default for InferenceConfig {
    fn default() -> Self {
        Self {
            provider: InferenceProvider::Disabled,
            model_registry_root: "./data/model-registry".to_string(),
            model_max_artifact_size_bytes: 512 * 1024 * 1024,
            warmup_iterations: 3,
            failure_policy: InferenceFailurePolicy::FailOpenToDeterministic,
            remote_grpc_endpoint: None,
            inference_timeout_ms: 2000,
            default_model_name: "primary".to_string(),
            default_model_version: "1.0.0".to_string(),
            default_model_stage: "PRODUCTION".to_string(),
        }
    }
}
