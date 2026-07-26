//! All configuration loading and every `std::env` access lives here —
//! nowhere else in the crate reads an environment variable directly
//! (enforced by `tests/architecture/layering_test.rs`).

pub mod backtest;
pub mod dataset;
pub mod features;
pub mod grpc;
pub mod inference;
pub mod label;
pub mod nats;
pub mod observability;
pub mod optimizer;
pub mod redis;
pub mod settings;
pub mod strategies;
pub mod validation;

pub use backtest::BacktestConfig;
pub use dataset::DatasetConfig;
pub use features::FeatureConfig;
pub use grpc::GrpcConfig;
pub use inference::{InferenceConfig, InferenceFailurePolicy, InferenceProvider};
pub use label::LabelConfig;
pub use nats::NatsConfig;
pub use observability::{LogFormat, ObservabilityConfig};
pub use optimizer::{OptimizerConfig, ResourceSchedulerConfig};
pub use redis::RedisConfig;
pub use settings::{DatabaseConfig, HealthConfig, PerformanceConfig, SecurityConfig, Settings};
pub use strategies::StrategyConfig;
pub use validation::{ConfigurationError, validate};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum SettingsLoadError {
    #[error("failed to build configuration: {0}")]
    Build(#[from] config::ConfigError),
    #[error(transparent)]
    Invalid(#[from] ConfigurationError),
}

/// Loads `config/default.toml`, layers `config/{APP_ENV}.toml` on top
/// (`APP_ENV` defaults to `development`), then layers environment
/// variables prefixed `QUANT_ENGINE` with `__` as the nesting separator
/// (e.g. `QUANT_ENGINE__GRPC__PORT=50051` -> `settings.grpc.port`), and
/// finally runs cross-field validation.
pub fn load() -> Result<Settings, SettingsLoadError> {
    let app_env = std::env::var("APP_ENV").unwrap_or_else(|_| "development".to_string());
    let config_dir =
        std::env::var("QUANT_ENGINE_CONFIG_DIR").unwrap_or_else(|_| "config".to_string());

    let builder = config::Config::builder()
        .add_source(config::File::with_name(&format!("{config_dir}/default")).required(false))
        .add_source(config::File::with_name(&format!("{config_dir}/{app_env}")).required(false))
        .add_source(
            config::Environment::with_prefix("QUANT_ENGINE")
                .separator("__")
                .try_parsing(true),
        );

    let raw = builder.build()?;
    let mut settings: Settings = raw.try_deserialize()?;
    if settings.engine_version.trim().is_empty() {
        settings.engine_version = env!("CARGO_PKG_VERSION").to_string();
    }

    validate(&settings)?;
    Ok(settings)
}

#[cfg(test)]
pub(crate) fn docker_tests_enabled() -> bool {
    matches!(
        std::env::var("RUN_DOCKER_TESTS").as_deref(),
        Ok("1" | "true" | "TRUE" | "yes" | "YES")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_without_any_config_files_present() {
        // SAFETY: test-only, single-threaded within this test.
        unsafe {
            std::env::set_var("QUANT_ENGINE_CONFIG_DIR", "/nonexistent-dir-for-test");
        }
        let settings = load();
        unsafe {
            std::env::remove_var("QUANT_ENGINE_CONFIG_DIR");
        }
        assert!(
            settings.is_ok(),
            "expected defaults to be sufficient: {settings:?}"
        );
    }
}
