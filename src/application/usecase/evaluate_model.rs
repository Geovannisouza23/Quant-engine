use std::sync::Arc;

use async_trait::async_trait;
use rust_decimal::Decimal;

use crate::application::ApplicationError;
use crate::application::dto::{EvaluateModelRequestDto, EvaluateModelResponseDto};
use crate::application::mapper::prediction_mapper::model_prediction_to_dto;
use crate::application::ports::input::EvaluateModelPort;
use crate::application::ports::output::{ModelInference, TaskExecutor};
use crate::domain::feature::{Feature, FeatureName, FeatureSet, FeatureValue, FeatureVersion};
use crate::domain::market::{MarketDataQualityReport, Symbol, Timeframe};
use crate::domain::shared::{Id, Percentage, Timestamp};

/// `"v1"` is a fixed, known-valid literal — this never fails in
/// practice; it exists only so a malformed `feature_schema_version` in
/// the request degrades to a sane default instead of rejecting the
/// whole call.
fn default_feature_version() -> FeatureVersion {
    #[allow(clippy::unwrap_used)]
    FeatureVersion::new("v1").unwrap()
}

/// The one use case (besides the model-inference branch of
/// `EvaluateMarketSignalUseCase`, once that's wired) that calls
/// `ModelInference::predict` directly — always through
/// `TaskExecutor::run_blocking`, per the uniform rule documented on
/// `ModelInference` itself (every provider, including the inherently
/// async `RemoteGrpcModel`, is only ever invoked from a blocking-pool
/// thread).
pub struct EvaluateModelUseCase<E: TaskExecutor> {
    model_inference: Arc<dyn ModelInference>,
    task_executor: Arc<E>,
}

impl<E: TaskExecutor> EvaluateModelUseCase<E> {
    pub fn new(model_inference: Arc<dyn ModelInference>, task_executor: Arc<E>) -> Self {
        Self {
            model_inference,
            task_executor,
        }
    }
}

#[async_trait]
impl<E: TaskExecutor> EvaluateModelPort for EvaluateModelUseCase<E> {
    async fn execute(
        &self,
        request: EvaluateModelRequestDto,
    ) -> Result<EvaluateModelResponseDto, ApplicationError> {
        // `EvaluateModel` takes features directly (not a candle series),
        // so there is no real symbol/timeframe to attach to the ad-hoc
        // `FeatureSet` this builds purely to satisfy `ModelInference`'s
        // signature — "NA"/1m are placeholders, never surfaced to a
        // caller.
        #[allow(clippy::unwrap_used)]
        let symbol = Symbol::new("NA").unwrap();
        let features: Vec<Feature> = request
            .features
            .iter()
            .filter_map(|entry| {
                let name = FeatureName::parse(&entry.name).ok()?;
                let value = if let Some(numeric) = &entry.numeric_value {
                    crate::domain::shared::parse_decimal_str(numeric)
                        .ok()
                        .map(FeatureValue::Numeric)
                } else if let Some(categorical) = &entry.categorical_value {
                    Some(FeatureValue::Categorical(categorical.clone()))
                } else {
                    entry.bool_value.map(FeatureValue::Bool)
                };
                Some(Feature::new(name, value))
            })
            .collect();

        let now = Timestamp::now();
        let feature_set = FeatureSet {
            feature_set_id: Id::generate(),
            schema_version: FeatureVersion::new(&request.feature_schema_version)
                .unwrap_or_else(|_| default_feature_version()),
            symbol,
            timeframe: Timeframe::M1,
            observation_timestamp: now,
            calculation_timestamp: now,
            features,
            quality: MarketDataQualityReport {
                total_candles: 0,
                valid_candles: 0,
                duplicate_candles: 0,
                gap_count: 0,
                out_of_order_candles: 0,
                stale_candles: 0,
                incomplete_candles: 0,
                quality_score: Percentage::new(Decimal::ONE),
                warnings: Vec::new(),
            },
            source_data_version: "inline".to_string(),
        };

        let model = self.model_inference.clone();
        let prediction = self
            .task_executor
            .run_blocking(move || model.predict(&feature_set))
            .await
            .map_err(ApplicationError::Executor)?
            .map_err(ApplicationError::ModelInference)?;

        Ok(EvaluateModelResponseDto {
            prediction: model_prediction_to_dto(&prediction),
        })
    }
}
