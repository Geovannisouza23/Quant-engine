use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct FeatureConfig {
    pub schema_version: String,
    pub historical_pipeline_parallelism: usize,
    pub max_concurrent_feature_jobs: usize,
    pub online_warmup_max_lookback: usize,
}

impl Default for FeatureConfig {
    fn default() -> Self {
        Self {
            schema_version: "v1".to_string(),
            historical_pipeline_parallelism: 4,
            max_concurrent_feature_jobs: 1,
            online_warmup_max_lookback: 200,
        }
    }
}
