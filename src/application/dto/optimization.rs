use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::backtest::{BacktestConfigDto, BacktestMetricsDto};
use super::market::CandleDto;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParameterRangeDto {
    pub name: String,
    pub min: Option<String>,
    pub max: Option<String>,
    pub step: Option<String>,
    pub choices: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunOptimizationRequestDto {
    pub request_id: String,
    pub base_config: BacktestConfigDto,
    pub candles: Vec<CandleDto>,
    pub search_space: Vec<ParameterRangeDto>,
    pub algorithm: String,
    pub objective: String,
    pub max_iterations: u32,
    pub walk_forward: bool,
    pub walk_forward_windows: u32,
    pub monte_carlo: bool,
    pub monte_carlo_runs: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunOptimizationResponseDto {
    pub optimization_id: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParameterAssignmentDto {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptimizationCandidateResultDto {
    pub parameters: Vec<ParameterAssignmentDto>,
    pub score: String,
    pub metrics: BacktestMetricsDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetOptimizationResultRequestDto {
    pub optimization_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetOptimizationResultResponseDto {
    pub optimization_id: String,
    pub status: String,
    pub best: Option<OptimizationCandidateResultDto>,
    pub top_results: Vec<OptimizationCandidateResultDto>,
    pub error_message: Option<String>,
    pub completed_at: Option<DateTime<Utc>>,
}
