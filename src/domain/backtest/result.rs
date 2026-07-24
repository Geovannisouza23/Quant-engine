use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::domain::shared::Timestamp;

use super::metrics::BacktestMetrics;
use super::trade::Trade;

/// `Serialize`/`Deserialize` derived for the Postgres-JSONB-persistence
/// reason documented on `domain::shared::Price`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestResult {
    pub trades: Vec<Trade>,
    pub equity_curve: Vec<(Timestamp, Decimal)>,
    pub metrics: BacktestMetrics,
    pub candles_processed: usize,
}
