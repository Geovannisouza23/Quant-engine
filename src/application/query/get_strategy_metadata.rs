use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::application::ApplicationError;
use crate::domain::strategy::StrategyRegistry;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StrategyMetadataDto {
    pub name: String,
    pub version: String,
    pub minimum_candles: u32,
}

pub struct GetStrategyMetadataQuery {
    strategy_registry: Arc<StrategyRegistry>,
}

impl GetStrategyMetadataQuery {
    pub fn new(strategy_registry: Arc<StrategyRegistry>) -> Self {
        Self { strategy_registry }
    }

    pub async fn execute(&self) -> Result<Vec<StrategyMetadataDto>, ApplicationError> {
        Ok(self
            .strategy_registry
            .metadata()
            .into_iter()
            .map(|m| StrategyMetadataDto {
                name: m.name.to_string(),
                version: m.version.to_string(),
                minimum_candles: m.minimum_candles as u32,
            })
            .collect())
    }
}
