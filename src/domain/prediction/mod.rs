pub mod model_metadata;
pub mod model_name;
pub mod model_version;
#[allow(clippy::module_inception)]
pub mod prediction;
pub mod prediction_confidence;
pub mod prediction_target;

pub use model_metadata::{ModelMetadata, ModelStage};
pub use model_name::ModelName;
pub use model_version::ModelVersion;
pub use prediction::ModelPrediction;
pub use prediction_confidence::PredictionConfidence;
pub use prediction_target::PredictionTarget;
