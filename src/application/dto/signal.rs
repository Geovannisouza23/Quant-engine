use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::market::{
    CandleDto, DataQualityReportDto, FundingSnapshotDto, NewsContextDto, OpenInterestSnapshotDto,
    OrderBookSnapshotDto,
};
use super::prediction::ModelPredictionDto;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluateSignalRequestDto {
    pub request_id: String,
    pub correlation_id: String,
    pub symbol: String,
    pub timeframe: String,
    pub candles: Vec<CandleDto>,
    pub order_book: Option<OrderBookSnapshotDto>,
    pub funding: Option<FundingSnapshotDto>,
    pub open_interest: Option<OpenInterestSnapshotDto>,
    pub news_context: Option<NewsContextDto>,
    pub requested_strategies: Vec<String>,
    pub params: HashMap<String, String>,
    pub requested_model: Option<String>,
    pub inference_mode: String,
    pub deadline: Option<DateTime<Utc>>,
    pub requested_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeatureEntryDto {
    pub name: String,
    pub numeric_value: Option<String>,
    pub categorical_value: Option<String>,
    pub bool_value: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(clippy::struct_field_names)]
pub struct EvaluateSignalResponseDto {
    pub signal_id: String,
    pub action: String,
    pub strategy: String,
    pub strategy_version: String,
    pub feature_version: String,
    pub market_regime: String,
    pub entry_price: Option<String>,
    pub stop_price: Option<String>,
    pub target_price: Option<String>,
    pub raw_confidence: String,
    pub model_prediction: Option<ModelPredictionDto>,
    pub adjusted_confidence: String,
    pub reasons: Vec<String>,
    pub indicators_used: Vec<String>,
    pub features: Vec<FeatureEntryDto>,
    pub data_quality: DataQualityReportDto,
    pub engine_version: String,
    pub model_version: Option<String>,
    pub inference_mode: String,
    pub created_at: DateTime<Utc>,
    pub valid_until: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyzeMarketRegimeRequestDto {
    pub request_id: String,
    pub symbol: String,
    pub timeframe: String,
    pub candles: Vec<CandleDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyzeMarketRegimeResponseDto {
    pub regime: String,
    pub confidence: String,
    pub reasons: Vec<String>,
    pub indicators_used: Vec<String>,
    pub detector_version: String,
    pub created_at: DateTime<Utc>,
    pub valid_until: DateTime<Utc>,
}
