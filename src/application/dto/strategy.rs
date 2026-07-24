use std::collections::HashMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidateStrategyRequestDto {
    pub strategy_name: String,
    pub strategy_version: String,
    pub params: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidateStrategyResponseDto {
    pub valid: bool,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub minimum_candles: u32,
    pub compatible_regimes: Vec<String>,
}
