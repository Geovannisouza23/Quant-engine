use serde::Deserialize;

/// `application::usecase::label_pending_decisions` — the live-labeling
/// background job that runs only inside `quant-realtime` (see
/// `app::lifecycle`). `horizon_candles` bounds how far forward
/// `label_calculator::calculate_label` looks past a decision;
/// `candle_history_capacity` bounds `infrastructure::repository::memory::
/// InMemoryCandleHistory`'s per-(symbol, timeframe) retention.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct LabelConfig {
    pub enabled: bool,
    pub horizon_candles: usize,
    pub check_interval_secs: u64,
    pub label_version: String,
    pub batch_size: usize,
    pub candle_history_capacity: usize,
}

impl Default for LabelConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            horizon_candles: 12,
            check_interval_secs: 30,
            label_version: "v1".to_string(),
            batch_size: 500,
            candle_history_capacity: 5000,
        }
    }
}
