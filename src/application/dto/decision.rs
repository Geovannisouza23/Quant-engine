use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisterDecisionOutcomeRequestDto {
    pub decision_id: String,
    pub order_created: bool,
    pub executed: bool,
    pub rejection_reason: Option<String>,
    pub entry_price: Option<String>,
    pub exit_price: Option<String>,
    pub quantity: Option<String>,
    pub fees: Option<String>,
    pub slippage: Option<String>,
    pub pnl: Option<String>,
    pub exit_reason: Option<String>,
    pub entry_at: Option<DateTime<Utc>>,
    pub exit_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisterDecisionOutcomeResponseDto {
    pub accepted: bool,
    pub training_record_id: String,
}
