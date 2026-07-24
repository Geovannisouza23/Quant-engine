//! One payload struct per quantitative event this service may publish
//! (wrapped in `EventEnvelope<T>` at the publish call site). PascalCase,
//! versioned via the envelope's `event_type` string suffix (e.g. a future
//! breaking change ships as `"SignalEvaluated.v2"`, never by mutating the
//! meaning of an existing field) — mirrors trading-core's outbox
//! convention exactly.
//!
//! Only quantitative events live here. Operational events
//! (`OrderSubmitted`, `OrderFilled`, `PositionOpened`, `RiskApproved`,
//! `BalanceChanged`, ...) belong to the Go Trading Core and are never
//! published by this crate.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

// --- Lifecycle ---------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuantEngineStarted {
    pub instance_id: String,
    pub engine_version: String,
    pub started_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuantEngineReady {
    pub instance_id: String,
    pub strategies_loaded: u32,
    pub ready_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuantEngineDegraded {
    pub instance_id: String,
    pub reason: String,
    pub degraded_at: DateTime<Utc>,
}

// --- Signal --------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignalEvaluated {
    pub signal_id: String,
    pub symbol: String,
    pub timeframe: String,
    pub action: String,
    pub strategy: String,
    pub confidence: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignalRejected {
    pub request_id: String,
    pub symbol: String,
    pub reason: String,
}

// --- Feature ---------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeatureSetCalculated {
    pub feature_set_id: String,
    pub symbol: String,
    pub timeframe: String,
    pub schema_version: String,
    pub deterministic_hash: String,
}

// --- Regime ------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketRegimeDetected {
    pub symbol: String,
    pub timeframe: String,
    pub regime: String,
    pub confidence: String,
}

// --- Model / prediction --------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelPredictionGenerated {
    pub model_name: String,
    pub model_version: String,
    pub feature_set_id: String,
    pub success_probability: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShadowPredictionGenerated {
    pub candidate_model_name: String,
    pub candidate_model_version: String,
    pub feature_set_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelPredictionDiverged {
    pub production_model_version: String,
    pub candidate_model_version: String,
    pub feature_set_id: String,
    pub divergence: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApprovedModelReloaded {
    pub model_name: String,
    pub model_version: String,
    pub stage: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApprovedModelReloadFailed {
    pub model_name: String,
    pub reason: String,
}

// --- Decision / dataset --------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecisionOutcomeRegistered {
    pub decision_id: String,
    pub training_record_id: String,
    pub order_created: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrainingRecordCreated {
    pub record_id: String,
    pub decision_id: String,
    pub label_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatasetExportRequested {
    pub export_id: String,
    pub dataset_name: String,
    pub dataset_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatasetExportStarted {
    pub export_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatasetExportCompleted {
    pub export_id: String,
    pub record_count: u64,
    pub dataset_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatasetExportFailed {
    pub export_id: String,
    pub reason: String,
}

// --- Backtest ------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestRequested {
    pub backtest_id: String,
    pub symbol: String,
    pub strategy_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestStarted {
    pub backtest_id: String,
    pub total_candles: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestProgressUpdated {
    pub backtest_id: String,
    pub candles_processed: u64,
    pub total_candles: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestCompleted {
    pub backtest_id: String,
    pub total_trades: u32,
    pub net_profit: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestFailed {
    pub backtest_id: String,
    pub reason: String,
}

// --- Optimization --------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptimizationRequested {
    pub optimization_id: String,
    pub strategy_name: String,
    pub algorithm: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptimizationCompleted {
    pub optimization_id: String,
    pub best_score: String,
    pub iterations_evaluated: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WalkForwardCompleted {
    pub optimization_id: String,
    pub windows_evaluated: u32,
    pub out_of_sample_score: String,
}

// --- Strategy --------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StrategyValidationCompleted {
    pub strategy_name: String,
    pub strategy_version: String,
    pub valid: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StrategyReloaded {
    pub strategy_name: String,
    pub strategy_version: String,
}
