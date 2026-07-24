//! Mechanical `protobuf <-> application::dto` conversions — one function
//! pair (or single direction, where the message only ever flows one way)
//! per wire message. No business logic: validation beyond "is this
//! syntactically convertible" belongs in `application::mapper`/the use
//! cases, not here.
//!
//! Direction convention: converting *inbound* (proto -> dto) data is
//! fallible (`GrpcMappingError`) because it's untrusted input; converting
//! *outbound* (dto -> proto) data is infallible — a use case has already
//! succeeded by the time we're building its response, so mapping it back
//! to wire form must never fail. Unrecognized enum values on the
//! outbound path fall back to the wire's `_UNSPECIFIED` variant rather
//! than panicking.

use chrono::{DateTime, Utc};
use rust_decimal::Decimal;

use crate::application::dto::{
    AnalyzeMarketRegimeRequestDto, AnalyzeMarketRegimeResponseDto, BacktestConfigDto,
    BacktestMetricsDto, CalculateFeaturesRequestDto, CalculateFeaturesResponseDto, CandleDto,
    DataQualityReportDto, EquityPointDto, EvaluateModelRequestDto, EvaluateModelResponseDto,
    EvaluateSignalRequestDto, EvaluateSignalResponseDto, ExportDatasetRequestDto,
    ExportDatasetResponseDto, FeatureEntryDto, FeatureSchemaEntryDto, FundingSnapshotDto,
    GetBacktestResultRequestDto, GetBacktestResultResponseDto, GetFeatureSchemaRequestDto,
    GetFeatureSchemaResponseDto, GetModelMetadataRequestDto, GetModelMetadataResponseDto,
    GetOptimizationResultRequestDto, GetOptimizationResultResponseDto, ModelPredictionDto,
    NewsContextDto, OpenInterestSnapshotDto, OptimizationCandidateResultDto, OrderBookLevelDto,
    OrderBookSnapshotDto, ParameterAssignmentDto, ParameterRangeDto,
    RegisterDecisionOutcomeRequestDto, RegisterDecisionOutcomeResponseDto,
    ReloadApprovedModelRequestDto, ReloadApprovedModelResponseDto, RunBacktestRequestDto,
    RunBacktestResponseDto, RunOptimizationRequestDto, RunOptimizationResponseDto, TradeRecordDto,
    ValidateStrategyRequestDto, ValidateStrategyResponseDto,
};
use crate::application::ports::output::BacktestRecord;
use crate::contracts::grpc::quant::v1 as pb;

#[derive(Debug, Clone, thiserror::Error)]
pub enum GrpcMappingError {
    #[error("missing required field: {0}")]
    MissingField(&'static str),
    #[error("invalid value {value} for enum field {field}")]
    InvalidEnumValue { field: &'static str, value: i32 },
}

// --- Timestamp / Duration helpers --------------------------------------

fn from_ts(ts: Option<prost_types::Timestamp>) -> Option<DateTime<Utc>> {
    ts.and_then(|t| DateTime::from_timestamp(t.seconds, t.nanos.max(0) as u32))
}

fn require_ts(
    ts: Option<prost_types::Timestamp>,
    field: &'static str,
) -> Result<DateTime<Utc>, GrpcMappingError> {
    from_ts(ts).ok_or(GrpcMappingError::MissingField(field))
}

fn to_ts(dt: DateTime<Utc>) -> prost_types::Timestamp {
    prost_types::Timestamp {
        seconds: dt.timestamp(),
        nanos: dt.timestamp_subsec_nanos() as i32,
    }
}

fn opt_ts(dt: Option<DateTime<Utc>>) -> Option<prost_types::Timestamp> {
    dt.map(to_ts)
}

fn duration_ms_to_proto(ms: u64) -> prost_types::Duration {
    prost_types::Duration {
        seconds: (ms / 1000) as i64,
        nanos: ((ms % 1000) * 1_000_000) as i32,
    }
}

fn non_empty(s: String) -> Option<String> {
    if s.is_empty() { None } else { Some(s) }
}

fn opt_str(s: Option<String>) -> String {
    s.unwrap_or_default()
}

// --- Enums ---------------------------------------------------------------

fn action_dto_to_proto(value: &str) -> pb::Action {
    match value {
        "BUY" => pb::Action::Buy,
        "SELL" => pb::Action::Sell,
        "HOLD" => pb::Action::Hold,
        _ => pb::Action::Unspecified,
    }
}

fn market_regime_dto_to_proto(value: &str) -> pb::MarketRegime {
    match value {
        "trending_up" => pb::MarketRegime::TrendingUp,
        "trending_down" => pb::MarketRegime::TrendingDown,
        "ranging" => pb::MarketRegime::Ranging,
        "high_volatility" => pb::MarketRegime::HighVolatility,
        "low_volatility" => pb::MarketRegime::LowVolatility,
        "breakout" => pb::MarketRegime::Breakout,
        "panic" => pb::MarketRegime::Panic,
        "illiquid" => pb::MarketRegime::Illiquid,
        "news_event" => pb::MarketRegime::NewsEvent,
        "unknown" => pb::MarketRegime::Unknown,
        _ => pb::MarketRegime::Unspecified,
    }
}

fn inference_mode_proto_to_dto(value: i32) -> String {
    match pb::InferenceMode::try_from(value).unwrap_or(pb::InferenceMode::Unspecified) {
        pb::InferenceMode::Production => "PRODUCTION".to_string(),
        pb::InferenceMode::Shadow => "SHADOW".to_string(),
        pb::InferenceMode::Compare => "COMPARE".to_string(),
        pb::InferenceMode::Disabled | pb::InferenceMode::Unspecified => "DISABLED".to_string(),
    }
}

fn inference_mode_dto_to_proto(value: &str) -> pb::InferenceMode {
    match value {
        "PRODUCTION" => pb::InferenceMode::Production,
        "SHADOW" => pb::InferenceMode::Shadow,
        "COMPARE" => pb::InferenceMode::Compare,
        _ => pb::InferenceMode::Disabled,
    }
}

fn news_direction_proto_to_dto(value: i32) -> Result<String, GrpcMappingError> {
    match pb::NewsDirection::try_from(value).map_err(|_| GrpcMappingError::InvalidEnumValue {
        field: "news_context.direction",
        value,
    })? {
        pb::NewsDirection::Bullish => Ok("BULLISH".to_string()),
        pb::NewsDirection::Bearish => Ok("BEARISH".to_string()),
        pb::NewsDirection::Neutral => Ok("NEUTRAL".to_string()),
        pb::NewsDirection::Unspecified => Err(GrpcMappingError::InvalidEnumValue {
            field: "news_context.direction",
            value,
        }),
    }
}

fn news_severity_proto_to_dto(value: i32) -> Result<String, GrpcMappingError> {
    match pb::NewsSeverity::try_from(value).map_err(|_| GrpcMappingError::InvalidEnumValue {
        field: "news_context.severity",
        value,
    })? {
        pb::NewsSeverity::Low => Ok("LOW".to_string()),
        pb::NewsSeverity::Medium => Ok("MEDIUM".to_string()),
        pb::NewsSeverity::High => Ok("HIGH".to_string()),
        pb::NewsSeverity::Critical => Ok("CRITICAL".to_string()),
        pb::NewsSeverity::Unspecified => Err(GrpcMappingError::InvalidEnumValue {
            field: "news_context.severity",
            value,
        }),
    }
}

fn execution_model_proto_to_dto(value: i32) -> String {
    match pb::ExecutionModel::try_from(value).unwrap_or(pb::ExecutionModel::Unspecified) {
        pb::ExecutionModel::ClosePrice => "CLOSE_PRICE".to_string(),
        pb::ExecutionModel::NextOpen => "NEXT_OPEN".to_string(),
        pb::ExecutionModel::Ohlc => "OHLC".to_string(),
        pb::ExecutionModel::Conservative | pb::ExecutionModel::Unspecified => {
            "CONSERVATIVE".to_string()
        }
    }
}

fn search_algorithm_proto_to_dto(value: i32) -> String {
    match pb::SearchAlgorithm::try_from(value).unwrap_or(pb::SearchAlgorithm::Unspecified) {
        pb::SearchAlgorithm::Grid => "GRID".to_string(),
        pb::SearchAlgorithm::Random | pb::SearchAlgorithm::Unspecified => "RANDOM".to_string(),
    }
}

fn optimization_objective_proto_to_dto(value: i32) -> String {
    match pb::OptimizationObjective::try_from(value)
        .unwrap_or(pb::OptimizationObjective::Unspecified)
    {
        pb::OptimizationObjective::ProfitFactor => "PROFIT_FACTOR".to_string(),
        pb::OptimizationObjective::Sharpe => "SHARPE".to_string(),
        pb::OptimizationObjective::Sortino => "SORTINO".to_string(),
        pb::OptimizationObjective::MinDrawdown => "MIN_DRAWDOWN".to_string(),
        pb::OptimizationObjective::RiskAdjustedReturn => "RISK_ADJUSTED_RETURN".to_string(),
        pb::OptimizationObjective::Stability => "STABILITY".to_string(),
        pb::OptimizationObjective::NetProfit | pb::OptimizationObjective::Unspecified => {
            "NET_PROFIT".to_string()
        }
    }
}

fn job_status_dto_to_proto(value: &str) -> pb::JobStatus {
    match value {
        "QUEUED" => pb::JobStatus::Queued,
        "RUNNING" => pb::JobStatus::Running,
        "COMPLETED" => pb::JobStatus::Completed,
        "FAILED" => pb::JobStatus::Failed,
        "CANCELLED" => pb::JobStatus::Cancelled,
        _ => pb::JobStatus::Unspecified,
    }
}

// --- Shared sub-messages --------------------------------------------------

fn candle_from_proto(c: &pb::Candle) -> Result<CandleDto, GrpcMappingError> {
    Ok(CandleDto {
        symbol: c.symbol.clone(),
        timeframe: c.timeframe.clone(),
        open_time: require_ts(c.open_time, "candle.open_time")?,
        close_time: require_ts(c.close_time, "candle.close_time")?,
        open: c.open.clone(),
        high: c.high.clone(),
        low: c.low.clone(),
        close: c.close.clone(),
        volume: c.volume.clone(),
        closed: c.closed,
    })
}

fn candles_from_proto(candles: &[pb::Candle]) -> Result<Vec<CandleDto>, GrpcMappingError> {
    candles.iter().map(candle_from_proto).collect()
}

fn order_book_level_from_proto(l: &pb::OrderBookLevel) -> OrderBookLevelDto {
    OrderBookLevelDto {
        price: l.price.clone(),
        quantity: l.quantity.clone(),
    }
}

fn order_book_snapshot_from_proto(
    s: &pb::OrderBookSnapshot,
) -> Result<OrderBookSnapshotDto, GrpcMappingError> {
    Ok(OrderBookSnapshotDto {
        timestamp: require_ts(s.timestamp, "order_book.timestamp")?,
        bids: s.bids.iter().map(order_book_level_from_proto).collect(),
        asks: s.asks.iter().map(order_book_level_from_proto).collect(),
    })
}

fn funding_snapshot_from_proto(
    f: &pb::FundingSnapshot,
) -> Result<FundingSnapshotDto, GrpcMappingError> {
    Ok(FundingSnapshotDto {
        funding_rate: f.funding_rate.clone(),
        next_funding_time: require_ts(f.next_funding_time, "funding.next_funding_time")?,
        observed_at: require_ts(f.observed_at, "funding.observed_at")?,
    })
}

fn open_interest_snapshot_from_proto(
    o: &pb::OpenInterestSnapshot,
) -> Result<OpenInterestSnapshotDto, GrpcMappingError> {
    Ok(OpenInterestSnapshotDto {
        open_interest: o.open_interest.clone(),
        observed_at: require_ts(o.observed_at, "open_interest.observed_at")?,
    })
}

fn news_context_from_proto(n: &pb::NewsContext) -> Result<NewsContextDto, GrpcMappingError> {
    Ok(NewsContextDto {
        event_type: n.event_type.clone(),
        direction: news_direction_proto_to_dto(n.direction)?,
        severity: news_severity_proto_to_dto(n.severity)?,
        confidence: n.confidence.clone(),
        affected_assets: n.affected_assets.clone(),
        action: n.action.clone(),
        source_count: n.source_count.max(0) as u32,
        has_official_source: n.has_official_source,
    })
}

fn data_quality_report_dto_to_proto(dto: &DataQualityReportDto) -> pb::DataQualityReport {
    pb::DataQualityReport {
        total_candles: dto.total_candles,
        valid_candles: dto.valid_candles,
        duplicate_candles: dto.duplicate_candles,
        gap_count: dto.gap_count,
        out_of_order_candles: dto.out_of_order_candles,
        stale_candles: dto.stale_candles,
        incomplete_candles: dto.incomplete_candles,
        quality_score: dto.quality_score.clone(),
        warnings: dto.warnings.clone(),
    }
}

fn feature_entry_from_proto(f: &pb::FeatureEntry) -> FeatureEntryDto {
    let (numeric_value, categorical_value, bool_value) = match &f.value {
        Some(pb::feature_entry::Value::NumericValue(v)) => (Some(v.clone()), None, None),
        Some(pb::feature_entry::Value::CategoricalValue(v)) => (None, Some(v.clone()), None),
        Some(pb::feature_entry::Value::BoolValue(v)) => (None, None, Some(*v)),
        None => (None, None, None),
    };
    FeatureEntryDto {
        name: f.name.clone(),
        numeric_value,
        categorical_value,
        bool_value,
    }
}

fn feature_entry_dto_to_proto(dto: &FeatureEntryDto) -> pb::FeatureEntry {
    let value = if let Some(v) = &dto.numeric_value {
        Some(pb::feature_entry::Value::NumericValue(v.clone()))
    } else if let Some(v) = &dto.categorical_value {
        Some(pb::feature_entry::Value::CategoricalValue(v.clone()))
    } else {
        dto.bool_value.map(pb::feature_entry::Value::BoolValue)
    };
    pb::FeatureEntry {
        name: dto.name.clone(),
        value,
    }
}

fn model_prediction_dto_to_proto(dto: &ModelPredictionDto) -> pb::ModelPrediction {
    pb::ModelPrediction {
        model_name: dto.model_name.clone(),
        model_version: dto.model_version.clone(),
        feature_schema_version: dto.feature_schema_version.clone(),
        predicted_target: dto.predicted_target.clone(),
        success_probability: dto.success_probability.clone(),
        expected_return: dto.expected_return.clone(),
        stop_probability: dto.stop_probability.clone(),
        confidence: dto.confidence.clone(),
        inference_timestamp: Some(to_ts(dto.inference_timestamp)),
        inference_duration: Some(duration_ms_to_proto(dto.inference_duration_ms)),
        warnings: dto.warnings.clone(),
    }
}

fn backtest_config_from_proto(c: &pb::BacktestConfig) -> BacktestConfigDto {
    BacktestConfigDto {
        symbol: c.symbol.clone(),
        timeframe: c.timeframe.clone(),
        strategy_name: c.strategy_name.clone(),
        strategy_version: c.strategy_version.clone(),
        strategy_params: c.strategy_params.clone(),
        initial_capital: c.initial_capital.clone(),
        fee_rate: c.fee_rate.clone(),
        slippage: c.slippage.clone(),
        execution_model: execution_model_proto_to_dto(c.execution_model),
        start_at: from_ts(c.start_at),
        end_at: from_ts(c.end_at),
        allow_short: c.allow_short,
        model_name: non_empty(c.model_name.clone()),
        model_version: non_empty(c.model_version.clone()),
        generate_training_records: c.generate_training_records,
    }
}

fn metric_str(value: &Option<String>) -> String {
    value.clone().unwrap_or_default()
}

fn backtest_metrics_dto_to_proto(dto: &BacktestMetricsDto) -> pb::BacktestMetrics {
    pb::BacktestMetrics {
        total_return: metric_str(&dto.total_return),
        net_profit: dto.net_profit.clone(),
        gross_profit: dto.gross_profit.clone(),
        gross_loss: dto.gross_loss.clone(),
        win_rate: metric_str(&dto.win_rate),
        loss_rate: metric_str(&dto.loss_rate),
        total_trades: dto.total_trades,
        winning_trades: dto.winning_trades,
        losing_trades: dto.losing_trades,
        average_trade: metric_str(&dto.average_trade),
        average_winner: metric_str(&dto.average_winner),
        average_loser: metric_str(&dto.average_loser),
        largest_winner: dto.largest_winner.clone(),
        largest_loser: dto.largest_loser.clone(),
        profit_factor: metric_str(&dto.profit_factor),
        payoff_ratio: metric_str(&dto.payoff_ratio),
        expectancy: metric_str(&dto.expectancy),
        max_drawdown: dto.max_drawdown.clone(),
        average_drawdown: dto.average_drawdown.clone(),
        recovery_factor: metric_str(&dto.recovery_factor),
        sharpe_ratio: metric_str(&dto.sharpe_ratio),
        sortino_ratio: metric_str(&dto.sortino_ratio),
        calmar_ratio: metric_str(&dto.calmar_ratio),
        volatility: metric_str(&dto.volatility),
        exposure_time_pct: metric_str(&dto.exposure_time_pct),
        average_holding_period_secs: metric_str(&dto.average_holding_period_secs),
        max_consecutive_wins: dto.max_consecutive_wins,
        max_consecutive_losses: dto.max_consecutive_losses,
        break_even_trades: dto.break_even_trades,
        total_fees: dto.total_fees.clone(),
        total_slippage: dto.total_slippage.clone(),
        final_equity: dto.final_equity.clone(),
        // Model-evaluation metrics (Brier score, calibration, precision/
        // recall/F1) aren't threaded through `BacktestMetricsDto` yet —
        // that requires a model-in-the-loop backtest run, which is a
        // separate, not-yet-wired feature. Reported as empty/zeroed
        // rather than invented.
        brier_score: String::new(),
        log_loss: String::new(),
        precision: String::new(),
        recall: String::new(),
        f1_score: String::new(),
        calibration_error: String::new(),
        prediction_coverage: String::new(),
        performance_by_regime: Default::default(),
        performance_by_strategy: Default::default(),
        performance_by_model: Default::default(),
    }
}

fn trade_record_dto_to_proto(dto: &TradeRecordDto) -> pb::TradeRecord {
    pb::TradeRecord {
        // `TradeRecordDto` doesn't carry a per-trade identifier today
        // (`domain::backtest::Trade` has none) — left empty rather than
        // fabricated.
        trade_id: String::new(),
        side: action_dto_to_proto(&dto.side) as i32,
        entry_price: dto.entry_price.clone(),
        exit_price: dto.exit_price.clone(),
        quantity: dto.quantity.clone(),
        entered_at: Some(to_ts(dto.entered_at)),
        exited_at: Some(to_ts(dto.exited_at)),
        pnl: dto.pnl.clone(),
        fees: dto.fees.clone(),
        slippage: dto.slippage.clone(),
        exit_reason: dto.exit_reason.clone(),
        mfe: dto.mfe.clone(),
        mae: dto.mae.clone(),
    }
}

fn equity_point_dto_to_proto(dto: &EquityPointDto) -> pb::EquityPoint {
    pb::EquityPoint {
        at: Some(to_ts(dto.at)),
        equity: dto.equity.clone(),
    }
}

fn parameter_range_from_proto(p: &pb::ParameterRange) -> ParameterRangeDto {
    ParameterRangeDto {
        name: p.name.clone(),
        min: non_empty(p.min.clone()),
        max: non_empty(p.max.clone()),
        step: non_empty(p.step.clone()),
        choices: p.choices.clone(),
    }
}

fn parameter_assignment_dto_to_proto(dto: &ParameterAssignmentDto) -> pb::ParameterAssignment {
    pb::ParameterAssignment {
        name: dto.name.clone(),
        value: dto.value.clone(),
    }
}

fn optimization_candidate_result_dto_to_proto(
    dto: &OptimizationCandidateResultDto,
) -> pb::OptimizationCandidateResult {
    pb::OptimizationCandidateResult {
        parameters: dto
            .parameters
            .iter()
            .map(parameter_assignment_dto_to_proto)
            .collect(),
        score: dto.score.clone(),
        metrics: Some(backtest_metrics_dto_to_proto(&dto.metrics)),
    }
}

// --- EvaluateSignal --------------------------------------------------------

pub fn evaluate_signal_request_from_proto(
    req: pb::EvaluateSignalRequest,
) -> Result<EvaluateSignalRequestDto, GrpcMappingError> {
    Ok(EvaluateSignalRequestDto {
        request_id: req.request_id,
        correlation_id: req.correlation_id,
        symbol: req.symbol,
        timeframe: req.timeframe,
        candles: candles_from_proto(&req.candles)?,
        order_book: req
            .order_book
            .as_ref()
            .map(order_book_snapshot_from_proto)
            .transpose()?,
        funding: req
            .funding
            .as_ref()
            .map(funding_snapshot_from_proto)
            .transpose()?,
        open_interest: req
            .open_interest
            .as_ref()
            .map(open_interest_snapshot_from_proto)
            .transpose()?,
        news_context: req
            .news_context
            .as_ref()
            .map(news_context_from_proto)
            .transpose()?,
        requested_strategies: req.requested_strategies,
        params: req.params,
        requested_model: non_empty(req.requested_model),
        inference_mode: inference_mode_proto_to_dto(req.inference_mode),
        deadline: from_ts(req.deadline),
        requested_at: from_ts(req.requested_at).unwrap_or_else(Utc::now),
    })
}

pub fn evaluate_signal_response_to_proto(
    dto: EvaluateSignalResponseDto,
) -> pb::EvaluateSignalResponse {
    pb::EvaluateSignalResponse {
        signal_id: dto.signal_id,
        action: action_dto_to_proto(&dto.action) as i32,
        strategy: dto.strategy,
        strategy_version: dto.strategy_version,
        feature_version: dto.feature_version,
        market_regime: market_regime_dto_to_proto(&dto.market_regime) as i32,
        entry_price: opt_str(dto.entry_price),
        stop_price: opt_str(dto.stop_price),
        target_price: opt_str(dto.target_price),
        raw_confidence: dto.raw_confidence,
        model_prediction: dto
            .model_prediction
            .as_ref()
            .map(model_prediction_dto_to_proto),
        adjusted_confidence: dto.adjusted_confidence,
        reasons: dto.reasons,
        indicators_used: dto.indicators_used,
        features: dto
            .features
            .iter()
            .map(feature_entry_dto_to_proto)
            .collect(),
        data_quality: Some(data_quality_report_dto_to_proto(&dto.data_quality)),
        engine_version: dto.engine_version,
        model_version: opt_str(dto.model_version),
        inference_mode: inference_mode_dto_to_proto(&dto.inference_mode) as i32,
        created_at: Some(to_ts(dto.created_at)),
        valid_until: Some(to_ts(dto.valid_until)),
    }
}

// --- CalculateFeatures -----------------------------------------------------

pub fn calculate_features_request_from_proto(
    req: pb::CalculateFeaturesRequest,
) -> Result<CalculateFeaturesRequestDto, GrpcMappingError> {
    Ok(CalculateFeaturesRequestDto {
        request_id: req.request_id,
        symbol: req.symbol,
        timeframe: req.timeframe,
        candles: candles_from_proto(&req.candles)?,
        order_book: req
            .order_book
            .as_ref()
            .map(order_book_snapshot_from_proto)
            .transpose()?,
        funding: req
            .funding
            .as_ref()
            .map(funding_snapshot_from_proto)
            .transpose()?,
        open_interest: req
            .open_interest
            .as_ref()
            .map(open_interest_snapshot_from_proto)
            .transpose()?,
        news_context: req
            .news_context
            .as_ref()
            .map(news_context_from_proto)
            .transpose()?,
        feature_schema_version: non_empty(req.feature_schema_version),
    })
}

pub fn calculate_features_response_to_proto(
    dto: CalculateFeaturesResponseDto,
) -> pb::CalculateFeaturesResponse {
    pb::CalculateFeaturesResponse {
        feature_set_id: dto.feature_set_id,
        schema_version: dto.schema_version,
        features: dto
            .features
            .iter()
            .map(feature_entry_dto_to_proto)
            .collect(),
        quality: Some(data_quality_report_dto_to_proto(&dto.quality)),
        deterministic_hash: dto.deterministic_hash,
        calculated_at: Some(to_ts(dto.calculated_at)),
    }
}

// --- AnalyzeMarketRegime -----------------------------------------------------

pub fn analyze_market_regime_request_from_proto(
    req: pb::AnalyzeMarketRegimeRequest,
) -> Result<AnalyzeMarketRegimeRequestDto, GrpcMappingError> {
    Ok(AnalyzeMarketRegimeRequestDto {
        request_id: req.request_id,
        symbol: req.symbol,
        timeframe: req.timeframe,
        candles: candles_from_proto(&req.candles)?,
    })
}

pub fn analyze_market_regime_response_to_proto(
    dto: AnalyzeMarketRegimeResponseDto,
) -> pb::AnalyzeMarketRegimeResponse {
    pb::AnalyzeMarketRegimeResponse {
        regime: market_regime_dto_to_proto(&dto.regime) as i32,
        confidence: dto.confidence,
        reasons: dto.reasons,
        indicators_used: dto.indicators_used,
        detector_version: dto.detector_version,
        created_at: Some(to_ts(dto.created_at)),
        valid_until: Some(to_ts(dto.valid_until)),
    }
}

// --- EvaluateModel -----------------------------------------------------------

pub fn evaluate_model_request_from_proto(req: pb::EvaluateModelRequest) -> EvaluateModelRequestDto {
    EvaluateModelRequestDto {
        request_id: req.request_id,
        model_name: req.model_name,
        model_version: non_empty(req.model_version),
        features: req.features.iter().map(feature_entry_from_proto).collect(),
        feature_schema_version: req.feature_schema_version,
    }
}

pub fn evaluate_model_response_to_proto(
    dto: EvaluateModelResponseDto,
) -> pb::EvaluateModelResponse {
    pb::EvaluateModelResponse {
        prediction: Some(model_prediction_dto_to_proto(&dto.prediction)),
    }
}

// --- RegisterDecisionOutcome --------------------------------------------------

pub fn register_decision_outcome_request_from_proto(
    req: pb::RegisterDecisionOutcomeRequest,
) -> RegisterDecisionOutcomeRequestDto {
    RegisterDecisionOutcomeRequestDto {
        decision_id: req.decision_id,
        order_created: req.order_created,
        executed: req.executed,
        rejection_reason: non_empty(req.rejection_reason),
        entry_price: non_empty(req.entry_price),
        exit_price: non_empty(req.exit_price),
        quantity: non_empty(req.quantity),
        fees: non_empty(req.fees),
        slippage: non_empty(req.slippage),
        pnl: non_empty(req.pnl),
        exit_reason: non_empty(req.exit_reason),
        entry_at: from_ts(req.entry_at),
        exit_at: from_ts(req.exit_at),
    }
}

pub fn register_decision_outcome_response_to_proto(
    dto: RegisterDecisionOutcomeResponseDto,
) -> pb::RegisterDecisionOutcomeResponse {
    pb::RegisterDecisionOutcomeResponse {
        accepted: dto.accepted,
        training_record_id: dto.training_record_id,
    }
}

// --- ValidateStrategy ----------------------------------------------------------

pub fn validate_strategy_request_from_proto(
    req: pb::ValidateStrategyRequest,
) -> ValidateStrategyRequestDto {
    ValidateStrategyRequestDto {
        strategy_name: req.strategy_name,
        strategy_version: req.strategy_version,
        params: req.params,
    }
}

pub fn validate_strategy_response_to_proto(
    dto: ValidateStrategyResponseDto,
) -> pb::ValidateStrategyResponse {
    pb::ValidateStrategyResponse {
        valid: dto.valid,
        errors: dto.errors,
        warnings: dto.warnings,
        minimum_candles: dto.minimum_candles,
        compatible_regimes: dto
            .compatible_regimes
            .iter()
            .map(|r| market_regime_dto_to_proto(r) as i32)
            .collect(),
    }
}

// --- RunBacktest / GetBacktestResult / StreamBacktestProgress ------------------

pub fn run_backtest_request_from_proto(
    req: pb::RunBacktestRequest,
) -> Result<RunBacktestRequestDto, GrpcMappingError> {
    let config = req.config.ok_or(GrpcMappingError::MissingField("config"))?;
    Ok(RunBacktestRequestDto {
        request_id: req.request_id,
        config: backtest_config_from_proto(&config),
        candles: candles_from_proto(&req.candles)?,
    })
}

pub fn run_backtest_response_to_proto(dto: RunBacktestResponseDto) -> pb::RunBacktestResponse {
    pb::RunBacktestResponse {
        backtest_id: dto.backtest_id,
        status: job_status_dto_to_proto(&dto.status) as i32,
    }
}

pub fn get_backtest_result_request_from_proto(
    req: pb::GetBacktestResultRequest,
) -> GetBacktestResultRequestDto {
    GetBacktestResultRequestDto {
        backtest_id: req.backtest_id,
    }
}

pub fn get_backtest_result_response_to_proto(
    dto: GetBacktestResultResponseDto,
) -> pb::GetBacktestResultResponse {
    pb::GetBacktestResultResponse {
        backtest_id: dto.backtest_id,
        status: job_status_dto_to_proto(&dto.status) as i32,
        metrics: dto.metrics.as_ref().map(backtest_metrics_dto_to_proto),
        trades: dto.trades.iter().map(trade_record_dto_to_proto).collect(),
        equity_curve: dto
            .equity_curve
            .iter()
            .map(equity_point_dto_to_proto)
            .collect(),
        error_message: opt_str(dto.error_message),
        completed_at: opt_ts(dto.completed_at),
    }
}

/// `StreamBacktestProgress` has no dedicated DTO (it streams directly off
/// `BacktestRepository`'s port-level `BacktestRecord`, polled by
/// `interfaces::grpc::service`) — this maps that port type straight to
/// wire form, the one mapper function in this file that doesn't go
/// through `application::dto`.
pub fn backtest_record_to_progress_proto(record: &BacktestRecord) -> pb::BacktestProgressResponse {
    let percent = if record.total_candles == 0 {
        Decimal::ZERO
    } else {
        Decimal::from(record.candles_processed)
            .checked_div(Decimal::from(record.total_candles))
            .unwrap_or(Decimal::ZERO)
            .checked_mul(Decimal::ONE_HUNDRED)
            .unwrap_or(Decimal::ZERO)
    };
    let status = match record.status {
        crate::application::ports::output::JobStatus::Queued => pb::JobStatus::Queued,
        crate::application::ports::output::JobStatus::Running => pb::JobStatus::Running,
        crate::application::ports::output::JobStatus::Completed => pb::JobStatus::Completed,
        crate::application::ports::output::JobStatus::Failed => pb::JobStatus::Failed,
        crate::application::ports::output::JobStatus::Cancelled => pb::JobStatus::Cancelled,
    };
    pb::BacktestProgressResponse {
        backtest_id: record.backtest_id.to_string(),
        status: status as i32,
        percent_complete: percent.normalize().to_string(),
        candles_processed: record.candles_processed,
        total_candles: record.total_candles,
        trades_so_far: record.trades_so_far,
        updated_at: Some(to_ts(
            record
                .completed_at
                .map(|t| t.value())
                .unwrap_or_else(Utc::now),
        )),
    }
}

// --- RunOptimization / GetOptimizationResult --------------------------------

pub fn run_optimization_request_from_proto(
    req: pb::RunOptimizationRequest,
) -> Result<RunOptimizationRequestDto, GrpcMappingError> {
    let base_config = req
        .base_config
        .ok_or(GrpcMappingError::MissingField("base_config"))?;
    Ok(RunOptimizationRequestDto {
        request_id: req.request_id,
        base_config: backtest_config_from_proto(&base_config),
        candles: candles_from_proto(&req.candles)?,
        search_space: req
            .search_space
            .iter()
            .map(parameter_range_from_proto)
            .collect(),
        algorithm: search_algorithm_proto_to_dto(req.algorithm),
        objective: optimization_objective_proto_to_dto(req.objective),
        max_iterations: req.max_iterations,
        walk_forward: req.walk_forward,
        walk_forward_windows: req.walk_forward_windows,
        monte_carlo: req.monte_carlo,
        monte_carlo_runs: req.monte_carlo_runs,
    })
}

pub fn run_optimization_response_to_proto(
    dto: RunOptimizationResponseDto,
) -> pb::RunOptimizationResponse {
    pb::RunOptimizationResponse {
        optimization_id: dto.optimization_id,
        status: job_status_dto_to_proto(&dto.status) as i32,
    }
}

pub fn get_optimization_result_request_from_proto(
    req: pb::GetOptimizationResultRequest,
) -> GetOptimizationResultRequestDto {
    GetOptimizationResultRequestDto {
        optimization_id: req.optimization_id,
    }
}

pub fn get_optimization_result_response_to_proto(
    dto: GetOptimizationResultResponseDto,
) -> pb::GetOptimizationResultResponse {
    pb::GetOptimizationResultResponse {
        optimization_id: dto.optimization_id,
        status: job_status_dto_to_proto(&dto.status) as i32,
        best: dto
            .best
            .as_ref()
            .map(optimization_candidate_result_dto_to_proto),
        top_results: dto
            .top_results
            .iter()
            .map(optimization_candidate_result_dto_to_proto)
            .collect(),
        error_message: opt_str(dto.error_message),
        completed_at: opt_ts(dto.completed_at),
    }
}

// --- ExportDataset -------------------------------------------------------------

pub fn export_dataset_request_from_proto(
    req: pb::ExportDatasetRequest,
) -> Result<ExportDatasetRequestDto, GrpcMappingError> {
    Ok(ExportDatasetRequestDto {
        request_id: req.request_id,
        dataset_name: req.dataset_name,
        dataset_version: req.dataset_version,
        symbols: req.symbols,
        timeframes: req.timeframes,
        start_at: require_ts(req.start_at, "start_at")?,
        end_at: require_ts(req.end_at, "end_at")?,
        label_version: req.label_version,
    })
}

pub fn export_dataset_response_to_proto(
    dto: ExportDatasetResponseDto,
) -> pb::ExportDatasetResponse {
    pb::ExportDatasetResponse {
        export_id: dto.export_id,
        status: job_status_dto_to_proto(&dto.status) as i32,
    }
}

// --- GetFeatureSchema ------------------------------------------------------------

pub fn get_feature_schema_request_from_proto(
    req: pb::GetFeatureSchemaRequest,
) -> GetFeatureSchemaRequestDto {
    GetFeatureSchemaRequestDto {
        schema_version: non_empty(req.schema_version),
    }
}

fn feature_schema_entry_dto_to_proto(dto: &FeatureSchemaEntryDto) -> pb::FeatureSchemaEntry {
    pb::FeatureSchemaEntry {
        name: dto.name.clone(),
        data_type: dto.data_type.clone(),
        description: dto.description.clone(),
        nullable: dto.nullable,
        source: dto.source.clone(),
    }
}

pub fn get_feature_schema_response_to_proto(
    dto: GetFeatureSchemaResponseDto,
) -> pb::GetFeatureSchemaResponse {
    pb::GetFeatureSchemaResponse {
        schema_version: dto.schema_version,
        features: dto
            .features
            .iter()
            .map(feature_schema_entry_dto_to_proto)
            .collect(),
    }
}

// --- GetModelMetadata / ReloadApprovedModel ---------------------------------------

pub fn get_model_metadata_request_from_proto(
    req: pb::GetModelMetadataRequest,
) -> GetModelMetadataRequestDto {
    GetModelMetadataRequestDto {
        model_name: req.model_name,
        model_version: non_empty(req.model_version),
    }
}

pub fn get_model_metadata_response_to_proto(
    dto: GetModelMetadataResponseDto,
) -> pb::GetModelMetadataResponse {
    pb::GetModelMetadataResponse {
        model_name: dto.model_name,
        model_version: dto.model_version,
        state: dto.state,
        feature_schema_version: dto.feature_schema_version,
        artifact_sha256: dto.artifact_sha256,
        approved_at: opt_ts(dto.approved_at),
        retired: dto.retired,
    }
}

pub fn reload_approved_model_request_from_proto(
    req: pb::ReloadApprovedModelRequest,
) -> ReloadApprovedModelRequestDto {
    ReloadApprovedModelRequestDto {
        model_name: req.model_name,
        stage: req.stage,
    }
}

pub fn reload_approved_model_response_to_proto(
    dto: ReloadApprovedModelResponseDto,
) -> pb::ReloadApprovedModelResponse {
    pb::ReloadApprovedModelResponse {
        reloaded: dto.reloaded,
        model_version: dto.model_version,
        message: dto.message,
    }
}
