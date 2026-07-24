use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CandleDto {
    pub symbol: String,
    pub timeframe: String,
    pub open_time: DateTime<Utc>,
    pub close_time: DateTime<Utc>,
    pub open: String,
    pub high: String,
    pub low: String,
    pub close: String,
    pub volume: String,
    pub closed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderBookLevelDto {
    pub price: String,
    pub quantity: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderBookSnapshotDto {
    pub timestamp: DateTime<Utc>,
    pub bids: Vec<OrderBookLevelDto>,
    pub asks: Vec<OrderBookLevelDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FundingSnapshotDto {
    pub funding_rate: String,
    pub next_funding_time: DateTime<Utc>,
    pub observed_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenInterestSnapshotDto {
    pub open_interest: String,
    pub observed_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewsContextDto {
    pub event_type: String,
    pub direction: String,
    pub severity: String,
    pub confidence: String,
    pub affected_assets: Vec<String>,
    pub action: String,
    pub source_count: u32,
    pub has_official_source: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataQualityReportDto {
    pub total_candles: u32,
    pub valid_candles: u32,
    pub duplicate_candles: u32,
    pub gap_count: u32,
    pub out_of_order_candles: u32,
    pub stale_candles: u32,
    pub incomplete_candles: u32,
    pub quality_score: String,
    pub warnings: Vec<String>,
}

/// The one place a wire decimal-string is unparsed here — DTOs stay
/// string-typed for money fields (matching the proto's own convention)
/// so `application::mapper` is the only layer that ever calls
/// `domain::shared::parse_decimal_str`.
pub fn decimal_to_string(value: Decimal) -> String {
    value.normalize().to_string()
}
