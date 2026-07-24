use thiserror::Error;

use super::settings::Settings;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ConfigurationError {
    #[error("{field} must be greater than zero")]
    MustBePositive { field: &'static str },
    #[error("{field} is empty but is required")]
    Required { field: &'static str },
    #[error(
        "resources.max_candles_per_job ({resources}) is smaller than backtest.max_candles_per_backtest ({backtest}) — backtests could never be admitted"
    )]
    InconsistentCandleLimits { resources: usize, backtest: usize },
}

/// Cross-field validation the `config`/`serde` deserialization pass can't
/// express on its own. Called once, right after `Settings::load`, so a
/// misconfigured deployment fails fast at startup rather than at the
/// first request.
pub fn validate(settings: &Settings) -> Result<(), ConfigurationError> {
    if settings.grpc.port == 0 {
        return Err(ConfigurationError::MustBePositive { field: "grpc.port" });
    }
    if settings.grpc.max_message_size_bytes == 0 {
        return Err(ConfigurationError::MustBePositive {
            field: "grpc.max_message_size_bytes",
        });
    }
    if settings.nats.url.trim().is_empty() {
        return Err(ConfigurationError::Required { field: "nats.url" });
    }
    if settings.database.required && settings.database.url.trim().is_empty() {
        return Err(ConfigurationError::Required {
            field: "database.url",
        });
    }
    if settings.resources.max_candles_per_job < settings.backtest.max_candles_per_backtest {
        return Err(ConfigurationError::InconsistentCandleLimits {
            resources: settings.resources.max_candles_per_job,
            backtest: settings.backtest.max_candles_per_backtest,
        });
    }
    if settings.security.max_candles_per_request == 0 {
        return Err(ConfigurationError::MustBePositive {
            field: "security.max_candles_per_request",
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_settings_are_valid() {
        assert!(validate(&Settings::default()).is_ok());
    }

    #[test]
    fn rejects_zero_grpc_port() {
        let mut settings = Settings::default();
        settings.grpc.port = 0;
        assert_eq!(
            validate(&settings),
            Err(ConfigurationError::MustBePositive { field: "grpc.port" })
        );
    }
}
