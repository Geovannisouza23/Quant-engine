use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct StrategyConfig {
    pub enabled_strategies: Vec<String>,
    pub default_strategy_name: String,
    pub default_ensemble_min_confidence: String,
    pub default_ensemble_max_divergence: String,
    pub max_requested_strategies: usize,
    pub max_params: usize,
}

impl Default for StrategyConfig {
    fn default() -> Self {
        Self {
            enabled_strategies: vec![
                "momentum".to_string(),
                "breakout".to_string(),
                "trend_following".to_string(),
                "mean_reversion".to_string(),
                "ensemble".to_string(),
            ],
            default_strategy_name: "trend_following".to_string(),
            default_ensemble_min_confidence: "0.35".to_string(),
            default_ensemble_max_divergence: "0.5".to_string(),
            max_requested_strategies: 10,
            max_params: 50,
        }
    }
}
