use std::sync::Arc;

use async_trait::async_trait;

use crate::application::ApplicationError;
use crate::application::dto::{ValidateStrategyRequestDto, ValidateStrategyResponseDto};
use crate::application::ports::input::ValidateStrategyPort;
use crate::domain::strategy::StrategyRegistry;

pub struct ValidateStrategyUseCase {
    strategy_registry: Arc<StrategyRegistry>,
}

impl ValidateStrategyUseCase {
    pub fn new(strategy_registry: Arc<StrategyRegistry>) -> Self {
        Self { strategy_registry }
    }
}

#[async_trait]
impl ValidateStrategyPort for ValidateStrategyUseCase {
    async fn execute(
        &self,
        request: ValidateStrategyRequestDto,
    ) -> Result<ValidateStrategyResponseDto, ApplicationError> {
        let Some(strategy) = self.strategy_registry.get(&request.strategy_name) else {
            return Ok(ValidateStrategyResponseDto {
                valid: false,
                errors: vec![format!(
                    "strategy '{}' is not registered",
                    request.strategy_name
                )],
                warnings: Vec::new(),
                minimum_candles: 0,
                compatible_regimes: Vec::new(),
            });
        };

        let mut warnings = Vec::new();
        if strategy.version().as_str() != request.strategy_version {
            warnings.push(format!(
                "requested version '{}' does not match the currently loaded version '{}'",
                request.strategy_version,
                strategy.version()
            ));
        }
        if request.params.is_empty() {
            warnings.push("no parameters supplied; strategy defaults will be used".to_string());
        }

        Ok(ValidateStrategyResponseDto {
            valid: true,
            errors: Vec::new(),
            warnings,
            minimum_candles: strategy.minimum_candles() as u32,
            compatible_regimes: strategy
                .compatible_regimes()
                .iter()
                .map(|r| r.as_str().to_string())
                .collect(),
        })
    }
}
