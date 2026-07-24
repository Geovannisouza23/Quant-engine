use std::sync::Mutex;

use chrono::Duration;
use ort::session::Session;
use ort::value::Tensor;
use rust_decimal::Decimal;

use crate::application::ports::output::{ModelInference, ModelInferenceError};
use crate::domain::feature::{FeatureName, FeatureSet, FeatureValue};
use crate::domain::prediction::{
    ModelMetadata, ModelPrediction, PredictionConfidence, PredictionTarget,
};
use crate::domain::shared::{Timestamp, decimal_from_f64, decimal_to_f64};

/// The **only** file in the crate that references `ort::*` directly —
/// every other layer talks to inference exclusively through the
/// `ModelInference` port. `Session::run` requires `&mut self`
/// internally, so the session is guarded by a `Mutex` (this is why
/// `predict` must always be called via `TaskExecutor::run_blocking`: a
/// std `Mutex` held across `.lock()` inside a synchronous call is fine
/// on a blocking-pool thread, but would be a blocking-inside-async
/// hazard anywhere else).
///
/// Input tensor construction is deliberately simple for this MVP: all
/// `Numeric` features from `FeatureName::ALL`, in that fixed enum order
/// (missing/categorical/bool features become `0.0`), forming one flat
/// `[1, N]` `f32` tensor. A production model would want its own
/// declared `input_spec` (which features, in which order) — tracked as
/// a follow-up once a real trained model's exact input contract is
/// known; this is genuinely functional against any ONNX model that
/// accepts a single `[1, N]` float tensor and returns a single scalar
/// (or first-element-relevant) output.
pub struct OnnxModel {
    session: Mutex<Session>,
    metadata: ModelMetadata,
}

impl OnnxModel {
    pub fn from_bytes(
        model_bytes: &[u8],
        metadata: ModelMetadata,
    ) -> Result<Self, ModelInferenceError> {
        let session = Session::builder()
            .map_err(|err| ModelInferenceError::InferenceFailed(err.to_string()))?
            .commit_from_memory(model_bytes)
            .map_err(|err| ModelInferenceError::InferenceFailed(err.to_string()))?;
        Ok(Self {
            session: Mutex::new(session),
            metadata,
        })
    }

    fn build_input_vector(features: &FeatureSet) -> Vec<f32> {
        FeatureName::ALL
            .iter()
            .map(|name| {
                features
                    .features
                    .iter()
                    .find(|f| f.name == *name)
                    .and_then(|f| f.value.as_ref())
                    .and_then(|v| match v {
                        FeatureValue::Numeric(d) => decimal_to_f64(*d).ok(),
                        _ => None,
                    })
                    .map(|v| v as f32)
                    .unwrap_or(0.0)
            })
            .collect()
    }

    /// Runs `warmup_iterations` inference passes with a synthetic
    /// zero-valued input, absorbing ONNX Runtime's lazy first-call
    /// allocation/kernel-selection cost before the model is live. Hard
    /// error on shape/NaN violations in the output; a slow-but-valid
    /// warm-up is otherwise silently accepted (metric emission is an
    /// `infrastructure::observability` concern, not this function's).
    pub fn warm_up(&self, iterations: u32) -> Result<(), ModelInferenceError> {
        let n = FeatureName::ALL.len();
        let dummy = vec![0.0f32; n];
        for _ in 0..iterations.max(1) {
            self.run_tensor(dummy.clone())?;
        }
        Ok(())
    }

    fn run_tensor(&self, input: Vec<f32>) -> Result<f32, ModelInferenceError> {
        let n = input.len();
        let tensor = Tensor::from_array(([1usize, n], input))
            .map_err(|err| ModelInferenceError::InferenceFailed(err.to_string()))?;

        let mut session = self.session.lock().map_err(|_| {
            ModelInferenceError::InferenceFailed("ONNX session mutex poisoned".to_string())
        })?;
        let outputs = session
            .run(ort::inputs![tensor])
            .map_err(|err| ModelInferenceError::InferenceFailed(err.to_string()))?;
        let Some((_, first_output)) = outputs.iter().next() else {
            return Err(ModelInferenceError::InferenceFailed(
                "model produced no outputs".to_string(),
            ));
        };
        let (_, values) = first_output
            .try_extract_tensor::<f32>()
            .map_err(|err| ModelInferenceError::InferenceFailed(err.to_string()))?;
        let value = values.first().copied().ok_or_else(|| {
            ModelInferenceError::InferenceFailed("model output tensor was empty".to_string())
        })?;
        if !value.is_finite() {
            return Err(ModelInferenceError::InferenceFailed(format!(
                "model produced a non-finite output: {value}"
            )));
        }
        Ok(value)
    }
}

impl ModelInference for OnnxModel {
    fn metadata(&self) -> Result<ModelMetadata, ModelInferenceError> {
        Ok(self.metadata.clone())
    }

    fn predict(&self, features: &FeatureSet) -> Result<ModelPrediction, ModelInferenceError> {
        let started = std::time::Instant::now();
        let input = Self::build_input_vector(features);

        // The FFI boundary into ONNX Runtime is defensively wrapped —
        // this is the one legitimate use of panic-catching in this
        // crate: containing a bug in a third-party native library, not
        // intentional control flow. A caught panic becomes a typed
        // error, never propagates.
        let raw = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.run_tensor(input)))
            .map_err(|_| {
                ModelInferenceError::InferenceFailed("ONNX inference panicked".to_string())
            })??;

        let probability_decimal = clamp_to_probability(
            decimal_from_f64(raw as f64)
                .map_err(|e| ModelInferenceError::InferenceFailed(e.to_string()))?,
        );
        let confidence = PredictionConfidence::new(probability_decimal)
            .map_err(|e| ModelInferenceError::InferenceFailed(e.to_string()))?;

        Ok(ModelPrediction {
            model_name: self.metadata.name.clone(),
            model_version: self.metadata.version.clone(),
            feature_schema_version: self.metadata.feature_schema_version.clone(),
            predicted_target: PredictionTarget::new("success_probability")
                .map_err(|e| ModelInferenceError::InferenceFailed(e.to_string()))?,
            success_probability: confidence,
            expected_return: Decimal::ZERO,
            stop_probability: PredictionConfidence::new(Decimal::ONE - probability_decimal)
                .map_err(|e| ModelInferenceError::InferenceFailed(e.to_string()))?,
            confidence,
            inference_timestamp: Timestamp::now(),
            inference_duration: Duration::milliseconds(started.elapsed().as_millis() as i64),
            warnings: Vec::new(),
        })
    }
}

fn clamp_to_probability(value: Decimal) -> Decimal {
    value.max(Decimal::ZERO).min(Decimal::ONE)
}
