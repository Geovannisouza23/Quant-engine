use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::market::{
    CandleDto, DataQualityReportDto, FundingSnapshotDto, NewsContextDto, OpenInterestSnapshotDto,
    OrderBookSnapshotDto,
};
use super::signal::FeatureEntryDto;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalculateFeaturesRequestDto {
    pub request_id: String,
    pub symbol: String,
    pub timeframe: String,
    pub candles: Vec<CandleDto>,
    pub order_book: Option<OrderBookSnapshotDto>,
    pub funding: Option<FundingSnapshotDto>,
    pub open_interest: Option<OpenInterestSnapshotDto>,
    pub news_context: Option<NewsContextDto>,
    pub feature_schema_version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalculateFeaturesResponseDto {
    pub feature_set_id: String,
    pub schema_version: String,
    pub features: Vec<FeatureEntryDto>,
    pub quality: DataQualityReportDto,
    pub deterministic_hash: String,
    pub calculated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeatureSchemaEntryDto {
    pub name: String,
    pub data_type: String,
    pub description: String,
    pub nullable: bool,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetFeatureSchemaRequestDto {
    pub schema_version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetFeatureSchemaResponseDto {
    pub schema_version: String,
    pub features: Vec<FeatureSchemaEntryDto>,
}
