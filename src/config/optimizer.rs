use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct OptimizerConfig {
    pub max_concurrent_optimizations: usize,
    pub default_max_iterations: u32,
    pub max_search_space_dimensions: usize,
    pub max_monte_carlo_runs: u32,
}

impl Default for OptimizerConfig {
    fn default() -> Self {
        Self {
            max_concurrent_optimizations: 1,
            default_max_iterations: 200,
            max_search_space_dimensions: 20,
            max_monte_carlo_runs: 1000,
        }
    }
}

/// Resource Scheduler knobs — admission control for the 4-vCPU deploy
/// target. `Backtest`/`FeatureBatch`/`Optimization` share one semaphore
/// when `heavy_job_mutual_exclusion` is `true` (the default): capping
/// each kind at 1 *and* keeping them from running simultaneously with
/// each other collapse into the same constraint at that point.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct ResourceSchedulerConfig {
    pub max_concurrent_backtests: usize,
    pub max_concurrent_feature_jobs: usize,
    pub max_concurrent_optimizations: usize,
    pub heavy_job_mutual_exclusion: bool,
    pub queue_depth_max: usize,
    pub admission_timeout_secs: u64,
    pub max_candles_per_job: usize,
    pub max_estimated_memory_mb: usize,
}

impl Default for ResourceSchedulerConfig {
    fn default() -> Self {
        Self {
            max_concurrent_backtests: 1,
            max_concurrent_feature_jobs: 1,
            max_concurrent_optimizations: 1,
            heavy_job_mutual_exclusion: true,
            queue_depth_max: 8,
            admission_timeout_secs: 30,
            max_candles_per_job: 1_000_000,
            max_estimated_memory_mb: 2048,
        }
    }
}
