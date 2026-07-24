use crate::application::ports::output::{ModelInference, ModelInferenceError};
use crate::domain::feature::FeatureSet;
use crate::domain::prediction::{ModelMetadata, ModelPrediction};

/// `InferenceMode::Disabled` — every call fails with `Disabled`, never
/// panics, never silently returns a fabricated prediction. This is the
/// default provider: the engine must work correctly (falling back to
/// pure deterministic strategy output) with inference off entirely.
#[derive(Debug, Clone, Copy, Default)]
pub struct DisabledModel;

impl ModelInference for DisabledModel {
    fn metadata(&self) -> Result<ModelMetadata, ModelInferenceError> {
        Err(ModelInferenceError::Disabled)
    }

    fn predict(&self, _features: &FeatureSet) -> Result<ModelPrediction, ModelInferenceError> {
        Err(ModelInferenceError::Disabled)
    }
}
