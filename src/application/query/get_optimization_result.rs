use std::sync::Arc;

use crate::application::ApplicationError;
use crate::application::dto::{
    GetOptimizationResultRequestDto, GetOptimizationResultResponseDto,
    OptimizationCandidateResultDto, ParameterAssignmentDto,
};
use crate::application::mapper::backtest_mapper::backtest_metrics_to_dto;
use crate::application::ports::output::{JobStatus, OptimizationRepository};
use crate::domain::backtest::{BacktestMetrics, MetricValue};
use crate::domain::optimizer::ParameterSet;

pub struct GetOptimizationResultQuery {
    repository: Arc<dyn OptimizationRepository>,
}

fn status_to_str(status: JobStatus) -> &'static str {
    match status {
        JobStatus::Queued => "QUEUED",
        JobStatus::Running => "RUNNING",
        JobStatus::Completed => "COMPLETED",
        JobStatus::Failed => "FAILED",
        JobStatus::Cancelled => "CANCELLED",
    }
}

fn undefined_metrics() -> BacktestMetrics {
    BacktestMetrics {
        total_return: MetricValue::Undefined,
        net_profit: Default::default(),
        gross_profit: Default::default(),
        gross_loss: Default::default(),
        win_rate: MetricValue::Undefined,
        loss_rate: MetricValue::Undefined,
        total_trades: 0,
        winning_trades: 0,
        losing_trades: 0,
        break_even_trades: 0,
        average_trade: MetricValue::Undefined,
        average_winner: MetricValue::Undefined,
        average_loser: MetricValue::Undefined,
        largest_winner: Default::default(),
        largest_loser: Default::default(),
        profit_factor: MetricValue::Undefined,
        payoff_ratio: MetricValue::Undefined,
        expectancy: MetricValue::Undefined,
        max_drawdown: Default::default(),
        average_drawdown: Default::default(),
        recovery_factor: MetricValue::Undefined,
        sharpe_ratio: MetricValue::Undefined,
        sortino_ratio: MetricValue::Undefined,
        calmar_ratio: MetricValue::Undefined,
        volatility: MetricValue::Undefined,
        exposure_time_pct: MetricValue::Undefined,
        average_holding_period_secs: MetricValue::Undefined,
        max_consecutive_wins: 0,
        max_consecutive_losses: 0,
        total_fees: Default::default(),
        total_slippage: Default::default(),
        final_equity: Default::default(),
    }
}

fn candidate_to_dto(
    set: &ParameterSet,
    score: rust_decimal::Decimal,
) -> OptimizationCandidateResultDto {
    OptimizationCandidateResultDto {
        parameters: set
            .entries()
            .iter()
            .map(|(name, value)| ParameterAssignmentDto {
                name: name.clone(),
                value: value.normalize().to_string(),
            })
            .collect(),
        score: score.normalize().to_string(),
        // Per-candidate `BacktestMetrics` aren't retained in
        // `OptimizationResult` today (only the scalar score is, to keep
        // the search loop's memory footprint bounded across potentially
        // thousands of candidates) — surfaced as an undefined/zeroed
        // metrics block here rather than re-running the backtest just to
        // populate it.
        metrics: backtest_metrics_to_dto(&undefined_metrics()),
    }
}

impl GetOptimizationResultQuery {
    pub fn new(repository: Arc<dyn OptimizationRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        request: GetOptimizationResultRequestDto,
    ) -> Result<GetOptimizationResultResponseDto, ApplicationError> {
        let id = request
            .optimization_id
            .parse()
            .map_err(|_| ApplicationError::Validation("invalid optimization_id".to_string()))?;
        let record = self
            .repository
            .get(id)
            .await?
            .ok_or_else(|| ApplicationError::NotFound(format!("optimization {id}")))?;

        let (best, top_results) = match &record.result {
            Some(result) => (
                Some(candidate_to_dto(&result.best_parameter_set, result.score)),
                result
                    .top_n(10)
                    .into_iter()
                    .map(|(set, score)| candidate_to_dto(set, *score))
                    .collect(),
            ),
            None => (None, Vec::new()),
        };

        Ok(GetOptimizationResultResponseDto {
            optimization_id: record.optimization_id.to_string(),
            status: status_to_str(record.status).to_string(),
            best,
            top_results,
            error_message: record.error_message,
            completed_at: record.completed_at.map(|t| t.value()),
        })
    }
}
