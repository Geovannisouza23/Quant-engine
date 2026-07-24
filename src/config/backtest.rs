use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct BacktestConfig {
    pub max_candles_per_backtest: usize,
    pub default_execution_model: String,
    pub max_concurrent_backtests: usize,
}

impl Default for BacktestConfig {
    fn default() -> Self {
        Self {
            max_candles_per_backtest: 1_000_000,
            default_execution_model: "conservative".to_string(),
            max_concurrent_backtests: 1,
        }
    }
}
