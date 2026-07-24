use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportDatasetRequestDto {
    pub request_id: String,
    pub dataset_name: String,
    pub dataset_version: String,
    pub symbols: Vec<String>,
    pub timeframes: Vec<String>,
    pub start_at: DateTime<Utc>,
    pub end_at: DateTime<Utc>,
    pub label_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportDatasetResponseDto {
    pub export_id: String,
    pub status: String,
}
