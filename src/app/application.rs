//! The composition root's final assembly step: takes every provider/
//! module built in `providers.rs`/`modules.rs` and wires them into the
//! concrete use cases, queries, and — ultimately — the `interfaces::grpc`
//! service and `interfaces::http` state that `src/bin/*` actually serve.

use std::sync::Arc;
use std::time::Duration;

use thiserror::Error;

use crate::application::ports::input::{
    AnalyzeRegimePort, CalculateFeaturesPort, EvaluateModelPort, EvaluateSignalPort,
    ExportDatasetPort, RegisterOutcomePort, ReloadModelPort, RunBacktestPort, RunOptimizationPort,
    ValidateStrategyPort,
};
use crate::application::query::{
    GetBacktestResultQuery, GetFeatureSchemaQuery, GetModelMetadataQuery,
    GetOptimizationResultQuery, HealthQuery,
};
use crate::application::usecase::{
    AnalyzeMarketRegimeUseCase, CalculateMarketFeaturesUseCase, EvaluateMarketSignalUseCase,
    EvaluateModelUseCase, ExportDatasetUseCase, LabelPendingDecisionsUseCase,
    RegisterDecisionOutcomeUseCase, ReloadApprovedModelUseCase, RunBacktestUseCase,
    RunOptimizationUseCase, ValidateStrategyUseCase,
};
use crate::config::{Settings, SettingsLoadError};
use crate::domain::dataset::LabelVersion;
use crate::domain::shared::{DomainError, parse_decimal_str};
use crate::domain::signal::Confidence;
use crate::infrastructure::cache::RedisDedupStore;
use crate::infrastructure::observability::metrics::MetricsHandle;
use crate::interfaces::grpc::service::QuantEngineGrpcService;
use crate::interfaces::http::HttpState;

use super::{modules, providers};

#[derive(Debug, Error)]
pub enum AppError {
    #[error(transparent)]
    Settings(#[from] SettingsLoadError),
    #[error(transparent)]
    Provider(#[from] providers::ProviderError),
    #[error(transparent)]
    Module(#[from] modules::ModuleError),
    #[error(transparent)]
    Domain(#[from] DomainError),
}

/// Everything a binary needs to actually serve traffic: the gRPC
/// service, the HTTP state, and the handful of extra handles
/// (`Arc<dyn Port>`s and, if NATS connected, a JetStream context) that
/// `interfaces::consumer` needs to start its two consumers. Built once,
/// at process start, by [`bootstrap`].
pub struct Application {
    pub settings: Settings,
    pub grpc_service: QuantEngineGrpcService,
    pub http_state: HttpState,
    pub register_outcome_port: Arc<dyn RegisterOutcomePort>,
    pub reload_model_port: Arc<dyn ReloadModelPort>,
    pub jetstream: Option<async_nats::jetstream::Context>,
    pub redis_dedup: Option<RedisDedupStore>,
    /// Only ever spawned by `app::lifecycle::run` (the `quant-realtime`
    /// binary) — `DecisionRepository`/`CandleHistory` are in-memory and
    /// per-process, so this job only has anything to do in the process
    /// that actually created the records (see `app::lifecycle`'s doc
    /// comment on `maybe_spawn_label_job`). Built here regardless, for
    /// every binary, so `bootstrap` doesn't need a worker-vs-realtime
    /// fork — it just costs one unused `Arc` in worker processes.
    pub label_pending_decisions: Arc<LabelPendingDecisionsUseCase>,
}

pub async fn bootstrap(
    settings: Settings,
    metrics_handle: MetricsHandle,
) -> Result<Application, AppError> {
    let clock = providers::build_clock();
    let identifiers = providers::build_identifier_generator();
    let task_executor = providers::build_task_executor();
    let resource_scheduler = providers::build_resource_scheduler(&settings);
    let (event_bus, jetstream) = providers::build_event_bus(&settings).await?;
    let redis_dedup = providers::build_redis_dedup_store(&settings).await?;
    let (backtest_repository, optimization_repository) =
        providers::build_backtest_repositories(&settings).await?;
    let decision_repository = providers::build_decision_repository();
    let feature_repository = providers::build_feature_repository();
    let dataset_sink = providers::build_dataset_sink(&settings);
    let model_registry = providers::build_model_registry(&settings);
    let model_inference = providers::build_model_inference(&settings).await?;

    let regime_detector = modules::build_regime_detector();
    let feature_schema_registry = modules::build_feature_schema_registry(&settings)?;
    let strategy_registry = modules::build_strategy_registry(&settings)?;

    let feature_schema_version =
        crate::domain::feature::FeatureVersion::new(&settings.feature.schema_version)?;
    let ensemble_min_confidence =
        Confidence::parse(&settings.strategy.default_ensemble_min_confidence)?;
    let ensemble_max_divergence =
        parse_decimal_str(&settings.strategy.default_ensemble_max_divergence)?;

    let candle_history = providers::build_candle_history(&settings);
    let label_version = LabelVersion::new(&settings.label.label_version)?;
    let label_pending_decisions = Arc::new(LabelPendingDecisionsUseCase::new(
        decision_repository.clone(),
        candle_history.clone(),
        regime_detector.clone(),
        label_version,
        settings.label.horizon_candles,
        settings.label.batch_size,
    ));
    let evaluate_signal: Arc<dyn EvaluateSignalPort> = Arc::new(EvaluateMarketSignalUseCase::new(
        strategy_registry.clone(),
        regime_detector.clone(),
        settings.strategy.default_strategy_name.clone(),
        ensemble_min_confidence,
        ensemble_max_divergence,
        feature_schema_version.clone(),
        settings.engine_version.clone(),
        clock.clone(),
        identifiers.clone(),
        event_bus.clone(),
        decision_repository.clone(),
        candle_history.clone(),
    ));

    let calculate_features: Arc<dyn CalculateFeaturesPort> =
        Arc::new(CalculateMarketFeaturesUseCase::new(
            regime_detector.clone(),
            feature_schema_version.clone(),
            clock.clone(),
            identifiers.clone(),
            feature_repository.clone(),
        ));

    let analyze_regime: Arc<dyn AnalyzeRegimePort> = Arc::new(AnalyzeMarketRegimeUseCase::new(
        regime_detector.clone(),
        clock.clone(),
    ));

    let evaluate_model: Arc<dyn EvaluateModelPort> = Arc::new(EvaluateModelUseCase::new(
        model_inference.clone(),
        task_executor.clone(),
    ));

    let register_outcome_port: Arc<dyn RegisterOutcomePort> =
        Arc::new(RegisterDecisionOutcomeUseCase::new(
            decision_repository.clone(),
            event_bus.clone(),
            clock.clone(),
        ));

    let validate_strategy: Arc<dyn ValidateStrategyPort> =
        Arc::new(ValidateStrategyUseCase::new(strategy_registry.clone()));

    let run_backtest: Arc<dyn RunBacktestPort> = Arc::new(RunBacktestUseCase::new(
        strategy_registry.clone(),
        regime_detector.clone(),
        resource_scheduler.clone(),
        backtest_repository.clone(),
        event_bus.clone(),
        clock.clone(),
        identifiers.clone(),
        task_executor.clone(),
        settings.backtest.max_candles_per_backtest,
    ));

    let run_optimization: Arc<dyn RunOptimizationPort> = Arc::new(RunOptimizationUseCase::new(
        strategy_registry.clone(),
        regime_detector.clone(),
        resource_scheduler.clone(),
        optimization_repository.clone(),
        event_bus.clone(),
        clock.clone(),
        identifiers.clone(),
        task_executor.clone(),
        settings.backtest.max_candles_per_backtest,
    ));

    let export_dataset: Arc<dyn ExportDatasetPort> = Arc::new(ExportDatasetUseCase::new(
        decision_repository.clone(),
        dataset_sink.clone(),
        resource_scheduler.clone(),
        event_bus.clone(),
        clock.clone(),
        identifiers.clone(),
        settings.engine_version.clone(),
    ));

    let reload_model_port: Arc<dyn ReloadModelPort> = Arc::new(ReloadApprovedModelUseCase::new(
        model_registry.clone(),
        event_bus.clone(),
        clock.clone(),
        settings.inference.model_max_artifact_size_bytes,
    ));

    let get_backtest_result = Arc::new(GetBacktestResultQuery::new(backtest_repository.clone()));
    let get_optimization_result = Arc::new(GetOptimizationResultQuery::new(
        optimization_repository.clone(),
    ));
    let get_feature_schema = Arc::new(GetFeatureSchemaQuery::new(feature_schema_registry));
    let get_model_metadata = Arc::new(GetModelMetadataQuery::new(model_registry.clone()));
    let health_query = Arc::new(HealthQuery::new(
        strategy_registry.clone(),
        resource_scheduler.clone(),
        settings.resources.queue_depth_max,
    ));

    let grpc_service = QuantEngineGrpcService::new(
        evaluate_signal,
        calculate_features,
        analyze_regime,
        evaluate_model,
        register_outcome_port.clone(),
        validate_strategy,
        run_backtest,
        run_optimization,
        export_dataset,
        reload_model_port.clone(),
        get_backtest_result,
        get_optimization_result,
        get_feature_schema,
        get_model_metadata,
        backtest_repository,
        settings.security.max_candles_per_request,
        Duration::from_secs(settings.performance.idempotency_cache_ttl_secs),
    );

    let http_state = HttpState {
        health_query,
        metrics_handle: Arc::new(metrics_handle),
    };

    Ok(Application {
        settings,
        grpc_service,
        http_state,
        register_outcome_port,
        reload_model_port,
        jetstream,
        redis_dedup,
        label_pending_decisions,
    })
}
