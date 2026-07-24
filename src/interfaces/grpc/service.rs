//! `QuantEngineService` implementation: parses each request into a DTO
//! (`super::mapper`), calls the matching `application::ports::input`
//! port or `application::query`, and maps the result back to wire form.
//! No business logic lives here — this is the thinnest possible layer
//! between tonic and `application`.

use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use futures::Stream;
use tonic::{Request, Response, Status};

use crate::application::ports::input::{
    AnalyzeRegimePort, CalculateFeaturesPort, EvaluateModelPort, EvaluateSignalPort,
    ExportDatasetPort, RegisterOutcomePort, ReloadModelPort, RunBacktestPort, RunOptimizationPort,
    ValidateStrategyPort,
};
use crate::application::ports::output::{BacktestRepository, JobStatus};
use crate::application::query::{
    GetBacktestResultQuery, GetFeatureSchemaQuery, GetModelMetadataQuery,
    GetOptimizationResultQuery,
};
use crate::contracts::grpc::quant::v1 as pb;
use crate::domain::shared::BacktestId;

use super::{error_mapper, mapper, validation};

pub struct QuantEngineGrpcService {
    evaluate_signal: Arc<dyn EvaluateSignalPort>,
    calculate_features: Arc<dyn CalculateFeaturesPort>,
    analyze_regime: Arc<dyn AnalyzeRegimePort>,
    evaluate_model: Arc<dyn EvaluateModelPort>,
    register_outcome: Arc<dyn RegisterOutcomePort>,
    validate_strategy: Arc<dyn ValidateStrategyPort>,
    run_backtest: Arc<dyn RunBacktestPort>,
    run_optimization: Arc<dyn RunOptimizationPort>,
    export_dataset: Arc<dyn ExportDatasetPort>,
    reload_model: Arc<dyn ReloadModelPort>,
    get_backtest_result: Arc<GetBacktestResultQuery>,
    get_optimization_result: Arc<GetOptimizationResultQuery>,
    get_feature_schema: Arc<GetFeatureSchemaQuery>,
    get_model_metadata: Arc<GetModelMetadataQuery>,
    backtest_repository: Arc<dyn BacktestRepository>,
    idempotency_cache: moka::future::Cache<String, Vec<u8>>,
    max_candles: usize,
    progress_poll_interval: Duration,
}

#[allow(clippy::too_many_arguments)]
impl QuantEngineGrpcService {
    pub fn new(
        evaluate_signal: Arc<dyn EvaluateSignalPort>,
        calculate_features: Arc<dyn CalculateFeaturesPort>,
        analyze_regime: Arc<dyn AnalyzeRegimePort>,
        evaluate_model: Arc<dyn EvaluateModelPort>,
        register_outcome: Arc<dyn RegisterOutcomePort>,
        validate_strategy: Arc<dyn ValidateStrategyPort>,
        run_backtest: Arc<dyn RunBacktestPort>,
        run_optimization: Arc<dyn RunOptimizationPort>,
        export_dataset: Arc<dyn ExportDatasetPort>,
        reload_model: Arc<dyn ReloadModelPort>,
        get_backtest_result: Arc<GetBacktestResultQuery>,
        get_optimization_result: Arc<GetOptimizationResultQuery>,
        get_feature_schema: Arc<GetFeatureSchemaQuery>,
        get_model_metadata: Arc<GetModelMetadataQuery>,
        backtest_repository: Arc<dyn BacktestRepository>,
        max_candles: usize,
        idempotency_ttl: Duration,
    ) -> Self {
        Self {
            evaluate_signal,
            calculate_features,
            analyze_regime,
            evaluate_model,
            register_outcome,
            validate_strategy,
            run_backtest,
            run_optimization,
            export_dataset,
            reload_model,
            get_backtest_result,
            get_optimization_result,
            get_feature_schema,
            get_model_metadata,
            backtest_repository,
            idempotency_cache: moka::future::Cache::builder()
                .max_capacity(10_000)
                .time_to_live(idempotency_ttl)
                .build(),
            max_candles,
            progress_poll_interval: Duration::from_millis(500),
        }
    }

    /// Replays a cached response for a repeated `request_id` instead of
    /// re-running `compute` — the safety net for RPCs whose retries
    /// would otherwise create a second backtest/optimization/export job.
    /// Skipped entirely when `request_id` is blank (some callers don't
    /// set it; those calls are simply never deduplicated).
    async fn idempotent<Res, Fut>(
        &self,
        rpc: &'static str,
        request_id: &str,
        compute: impl FnOnce() -> Fut,
    ) -> Result<Res, Status>
    where
        Res: prost::Message + Default + Clone,
        Fut: std::future::Future<Output = Result<Res, Status>>,
    {
        if request_id.is_empty() {
            return compute().await;
        }
        let key = format!("{rpc}:{request_id}");
        if let Some(cached) = self.idempotency_cache.get(&key).await {
            return Res::decode(cached.as_slice())
                .map_err(|err| Status::internal(format!("idempotency cache corrupted: {err}")));
        }
        let response = compute().await?;
        let mut buf = Vec::new();
        if prost::Message::encode(&response, &mut buf).is_ok() {
            self.idempotency_cache.insert(key, buf).await;
        }
        Ok(response)
    }
}

#[async_trait::async_trait]
impl pb::quant_engine_service_server::QuantEngineService for QuantEngineGrpcService {
    async fn evaluate_signal(
        &self,
        request: Request<pb::EvaluateSignalRequest>,
    ) -> Result<Response<pb::EvaluateSignalResponse>, Status> {
        let req = request.into_inner();
        validation::require_non_empty("symbol", &req.symbol)?;
        validation::require_non_empty("timeframe", &req.timeframe)?;
        validation::require_candle_count_within_limit(req.candles.len(), self.max_candles)?;
        let request_id = req.request_id.clone();
        let dto = mapper::evaluate_signal_request_from_proto(req)
            .map_err(error_mapper::grpc_mapping_error_to_status)?;
        let port = self.evaluate_signal.clone();
        let response = self
            .idempotent("EvaluateSignal", &request_id, move || async move {
                port.execute(dto)
                    .await
                    .map(mapper::evaluate_signal_response_to_proto)
                    .map_err(error_mapper::application_error_to_status)
            })
            .await?;
        Ok(Response::new(response))
    }

    async fn calculate_features(
        &self,
        request: Request<pb::CalculateFeaturesRequest>,
    ) -> Result<Response<pb::CalculateFeaturesResponse>, Status> {
        let req = request.into_inner();
        validation::require_non_empty("symbol", &req.symbol)?;
        validation::require_candle_count_within_limit(req.candles.len(), self.max_candles)?;
        let request_id = req.request_id.clone();
        let dto = mapper::calculate_features_request_from_proto(req)
            .map_err(error_mapper::grpc_mapping_error_to_status)?;
        let port = self.calculate_features.clone();
        let response = self
            .idempotent("CalculateFeatures", &request_id, move || async move {
                port.execute(dto)
                    .await
                    .map(mapper::calculate_features_response_to_proto)
                    .map_err(error_mapper::application_error_to_status)
            })
            .await?;
        Ok(Response::new(response))
    }

    async fn analyze_market_regime(
        &self,
        request: Request<pb::AnalyzeMarketRegimeRequest>,
    ) -> Result<Response<pb::AnalyzeMarketRegimeResponse>, Status> {
        let req = request.into_inner();
        validation::require_candle_count_within_limit(req.candles.len(), self.max_candles)?;
        let request_id = req.request_id.clone();
        let dto = mapper::analyze_market_regime_request_from_proto(req)
            .map_err(error_mapper::grpc_mapping_error_to_status)?;
        let port = self.analyze_regime.clone();
        let response = self
            .idempotent("AnalyzeMarketRegime", &request_id, move || async move {
                port.execute(dto)
                    .await
                    .map(mapper::analyze_market_regime_response_to_proto)
                    .map_err(error_mapper::application_error_to_status)
            })
            .await?;
        Ok(Response::new(response))
    }

    async fn evaluate_model(
        &self,
        request: Request<pb::EvaluateModelRequest>,
    ) -> Result<Response<pb::EvaluateModelResponse>, Status> {
        let req = request.into_inner();
        validation::require_non_empty("model_name", &req.model_name)?;
        let request_id = req.request_id.clone();
        let dto = mapper::evaluate_model_request_from_proto(req);
        let port = self.evaluate_model.clone();
        let response = self
            .idempotent("EvaluateModel", &request_id, move || async move {
                port.execute(dto)
                    .await
                    .map(mapper::evaluate_model_response_to_proto)
                    .map_err(error_mapper::application_error_to_status)
            })
            .await?;
        Ok(Response::new(response))
    }

    async fn register_decision_outcome(
        &self,
        request: Request<pb::RegisterDecisionOutcomeRequest>,
    ) -> Result<Response<pb::RegisterDecisionOutcomeResponse>, Status> {
        let req = request.into_inner();
        validation::require_non_empty("decision_id", &req.decision_id)?;
        let dto = mapper::register_decision_outcome_request_from_proto(req);
        // No moka caching here: idempotency for this RPC is keyed on
        // `decision_id` and enforced durably (survives a restart) inside
        // `RegisterDecisionOutcomeUseCase`/its Postgres-backed repository
        // — a stronger guarantee than the in-memory cache gives the
        // other RPCs.
        let response = self
            .register_outcome
            .execute(dto)
            .await
            .map(mapper::register_decision_outcome_response_to_proto)
            .map_err(error_mapper::application_error_to_status)?;
        Ok(Response::new(response))
    }

    async fn validate_strategy(
        &self,
        request: Request<pb::ValidateStrategyRequest>,
    ) -> Result<Response<pb::ValidateStrategyResponse>, Status> {
        let dto = mapper::validate_strategy_request_from_proto(request.into_inner());
        let response = self
            .validate_strategy
            .execute(dto)
            .await
            .map(mapper::validate_strategy_response_to_proto)
            .map_err(error_mapper::application_error_to_status)?;
        Ok(Response::new(response))
    }

    async fn run_backtest(
        &self,
        request: Request<pb::RunBacktestRequest>,
    ) -> Result<Response<pb::RunBacktestResponse>, Status> {
        let req = request.into_inner();
        validation::require_candle_count_within_limit(req.candles.len(), self.max_candles)?;
        let request_id = req.request_id.clone();
        let dto = mapper::run_backtest_request_from_proto(req)
            .map_err(error_mapper::grpc_mapping_error_to_status)?;
        let port = self.run_backtest.clone();
        let response = self
            .idempotent("RunBacktest", &request_id, move || async move {
                port.execute(dto)
                    .await
                    .map(mapper::run_backtest_response_to_proto)
                    .map_err(error_mapper::application_error_to_status)
            })
            .await?;
        Ok(Response::new(response))
    }

    async fn get_backtest_result(
        &self,
        request: Request<pb::GetBacktestResultRequest>,
    ) -> Result<Response<pb::GetBacktestResultResponse>, Status> {
        let dto = mapper::get_backtest_result_request_from_proto(request.into_inner());
        let response = self
            .get_backtest_result
            .execute(dto)
            .await
            .map(mapper::get_backtest_result_response_to_proto)
            .map_err(error_mapper::application_error_to_status)?;
        Ok(Response::new(response))
    }

    type StreamBacktestProgressStream =
        Pin<Box<dyn Stream<Item = Result<pb::BacktestProgressResponse, Status>> + Send>>;

    async fn stream_backtest_progress(
        &self,
        request: Request<pb::StreamBacktestProgressRequest>,
    ) -> Result<Response<Self::StreamBacktestProgressStream>, Status> {
        let req = request.into_inner();
        let backtest_id: BacktestId = req
            .backtest_id
            .parse()
            .map_err(|_| Status::invalid_argument("invalid backtest_id"))?;
        let repo = self.backtest_repository.clone();
        let interval = self.progress_poll_interval;

        let stream = futures::stream::unfold(
            (repo, backtest_id, false, true, interval),
            |(repo, id, done, is_first, interval)| async move {
                if done {
                    return None;
                }
                if !is_first {
                    tokio::time::sleep(interval).await;
                }
                match repo.get(id).await {
                    Ok(Some(record)) => {
                        let terminal = matches!(
                            record.status,
                            JobStatus::Completed | JobStatus::Failed | JobStatus::Cancelled
                        );
                        let item = Ok(mapper::backtest_record_to_progress_proto(&record));
                        Some((item, (repo, id, terminal, false, interval)))
                    }
                    Ok(None) => Some((
                        Err(Status::not_found(format!("backtest {id} not found"))),
                        (repo, id, true, false, interval),
                    )),
                    Err(err) => Some((
                        Err(Status::internal(err.to_string())),
                        (repo, id, true, false, interval),
                    )),
                }
            },
        );
        Ok(Response::new(Box::pin(stream)))
    }

    async fn run_optimization(
        &self,
        request: Request<pb::RunOptimizationRequest>,
    ) -> Result<Response<pb::RunOptimizationResponse>, Status> {
        let req = request.into_inner();
        validation::require_candle_count_within_limit(req.candles.len(), self.max_candles)?;
        let request_id = req.request_id.clone();
        let dto = mapper::run_optimization_request_from_proto(req)
            .map_err(error_mapper::grpc_mapping_error_to_status)?;
        let port = self.run_optimization.clone();
        let response = self
            .idempotent("RunOptimization", &request_id, move || async move {
                port.execute(dto)
                    .await
                    .map(mapper::run_optimization_response_to_proto)
                    .map_err(error_mapper::application_error_to_status)
            })
            .await?;
        Ok(Response::new(response))
    }

    async fn get_optimization_result(
        &self,
        request: Request<pb::GetOptimizationResultRequest>,
    ) -> Result<Response<pb::GetOptimizationResultResponse>, Status> {
        let dto = mapper::get_optimization_result_request_from_proto(request.into_inner());
        let response = self
            .get_optimization_result
            .execute(dto)
            .await
            .map(mapper::get_optimization_result_response_to_proto)
            .map_err(error_mapper::application_error_to_status)?;
        Ok(Response::new(response))
    }

    async fn export_dataset(
        &self,
        request: Request<pb::ExportDatasetRequest>,
    ) -> Result<Response<pb::ExportDatasetResponse>, Status> {
        let req = request.into_inner();
        validation::require_non_empty("dataset_name", &req.dataset_name)?;
        validation::require_non_empty("dataset_version", &req.dataset_version)?;
        let request_id = req.request_id.clone();
        let dto = mapper::export_dataset_request_from_proto(req)
            .map_err(error_mapper::grpc_mapping_error_to_status)?;
        let port = self.export_dataset.clone();
        let response = self
            .idempotent("ExportDataset", &request_id, move || async move {
                port.execute(dto)
                    .await
                    .map(mapper::export_dataset_response_to_proto)
                    .map_err(error_mapper::application_error_to_status)
            })
            .await?;
        Ok(Response::new(response))
    }

    async fn get_feature_schema(
        &self,
        request: Request<pb::GetFeatureSchemaRequest>,
    ) -> Result<Response<pb::GetFeatureSchemaResponse>, Status> {
        let dto = mapper::get_feature_schema_request_from_proto(request.into_inner());
        let response = self
            .get_feature_schema
            .execute(dto)
            .await
            .map(mapper::get_feature_schema_response_to_proto)
            .map_err(error_mapper::application_error_to_status)?;
        Ok(Response::new(response))
    }

    async fn get_model_metadata(
        &self,
        request: Request<pb::GetModelMetadataRequest>,
    ) -> Result<Response<pb::GetModelMetadataResponse>, Status> {
        let req = request.into_inner();
        validation::require_non_empty("model_name", &req.model_name)?;
        let dto = mapper::get_model_metadata_request_from_proto(req);
        let response = self
            .get_model_metadata
            .execute(dto)
            .await
            .map(mapper::get_model_metadata_response_to_proto)
            .map_err(error_mapper::application_error_to_status)?;
        Ok(Response::new(response))
    }

    async fn reload_approved_model(
        &self,
        request: Request<pb::ReloadApprovedModelRequest>,
    ) -> Result<Response<pb::ReloadApprovedModelResponse>, Status> {
        let req = request.into_inner();
        validation::require_non_empty("model_name", &req.model_name)?;
        validation::require_non_empty("stage", &req.stage)?;
        let dto = mapper::reload_approved_model_request_from_proto(req);
        let response = self
            .reload_model
            .execute(dto)
            .await
            .map(mapper::reload_approved_model_response_to_proto)
            .map_err(error_mapper::application_error_to_status)?;
        Ok(Response::new(response))
    }
}
