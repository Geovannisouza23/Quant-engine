use serde::Deserialize;

use super::backtest::BacktestConfig;
use super::dataset::DatasetConfig;
use super::features::FeatureConfig;
use super::grpc::GrpcConfig;
use super::inference::InferenceConfig;
use super::label::LabelConfig;
use super::nats::NatsConfig;
use super::observability::ObservabilityConfig;
use super::optimizer::{OptimizerConfig, ResourceSchedulerConfig};
use super::redis::RedisConfig;
use super::strategies::StrategyConfig;

/// Optional local persistence. Promoted from "nice to have" to
/// effectively required the moment `RegisterDecisionOutcome` is
/// exercised (outcomes must survive a process restart) — see
/// docs/decisions. `required = false` lets `quant-realtime` boot without
/// Postgres for local iteration on the parts of the surface that don't
/// touch decision/training records.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct DatabaseConfig {
    pub url: String,
    pub required: bool,
    pub max_connections: u32,
    pub connect_timeout_secs: u64,
}

impl Default for DatabaseConfig {
    fn default() -> Self {
        Self {
            url: "postgres://quant:quant@localhost:5433/quant_engine".to_string(),
            required: false,
            max_connections: 10,
            connect_timeout_secs: 5,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct SecurityConfig {
    pub max_request_size_bytes: usize,
    pub max_candles_per_request: usize,
    pub max_strategies_per_request: usize,
    pub max_params_per_request: usize,
    pub rate_limit_per_minute: Option<u32>,
}

impl Default for SecurityConfig {
    fn default() -> Self {
        Self {
            max_request_size_bytes: 16 * 1024 * 1024,
            max_candles_per_request: 100_000,
            max_strategies_per_request: 10,
            max_params_per_request: 50,
            rate_limit_per_minute: None,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct HealthConfig {
    pub startup_grace_period_secs: u64,
}

impl Default for HealthConfig {
    fn default() -> Self {
        Self {
            startup_grace_period_secs: 5,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct PerformanceConfig {
    pub blocking_pool_threads: usize,
    pub idempotency_cache_capacity: u64,
    pub idempotency_cache_ttl_secs: u64,
}

impl Default for PerformanceConfig {
    fn default() -> Self {
        Self {
            blocking_pool_threads: 8,
            idempotency_cache_capacity: 10_000,
            idempotency_cache_ttl_secs: 300,
        }
    }
}

/// Root configuration. Loaded once at startup by `Settings::load` and
/// treated as immutable thereafter — nothing downstream mutates it.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct Settings {
    pub grpc: GrpcConfig,
    pub nats: NatsConfig,
    pub redis: RedisConfig,
    pub label: LabelConfig,
    pub database: DatabaseConfig,
    pub observability: ObservabilityConfig,
    pub strategy: StrategyConfig,
    pub feature: FeatureConfig,
    pub backtest: BacktestConfig,
    pub optimizer: OptimizerConfig,
    pub resources: ResourceSchedulerConfig,
    pub inference: InferenceConfig,
    pub dataset: DatasetConfig,
    pub security: SecurityConfig,
    pub health: HealthConfig,
    pub performance: PerformanceConfig,
    pub engine_version: String,
}
