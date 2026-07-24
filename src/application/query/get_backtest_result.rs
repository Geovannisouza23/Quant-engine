use std::sync::Arc;

use crate::application::ApplicationError;
use crate::application::dto::{
    BacktestMetricsDto, EquityPointDto, GetBacktestResultRequestDto, GetBacktestResultResponseDto,
    TradeRecordDto,
};
use crate::application::mapper::backtest_mapper::{
    backtest_metrics_to_dto, equity_point_to_dto, trade_to_dto,
};
use crate::application::ports::output::{BacktestRepository, JobStatus};

pub struct GetBacktestResultQuery {
    backtest_repository: Arc<dyn BacktestRepository>,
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

impl GetBacktestResultQuery {
    pub fn new(backtest_repository: Arc<dyn BacktestRepository>) -> Self {
        Self {
            backtest_repository,
        }
    }

    pub async fn execute(
        &self,
        request: GetBacktestResultRequestDto,
    ) -> Result<GetBacktestResultResponseDto, ApplicationError> {
        let id = request
            .backtest_id
            .parse()
            .map_err(|_| ApplicationError::Validation("invalid backtest_id".to_string()))?;
        let record = self
            .backtest_repository
            .get(id)
            .await?
            .ok_or_else(|| ApplicationError::NotFound(format!("backtest {id}")))?;

        let (metrics, trades, equity_curve): (
            Option<BacktestMetricsDto>,
            Vec<TradeRecordDto>,
            Vec<EquityPointDto>,
        ) = match &record.result {
            Some(result) => (
                Some(backtest_metrics_to_dto(&result.metrics)),
                result.trades.iter().map(trade_to_dto).collect(),
                result
                    .equity_curve
                    .iter()
                    .map(equity_point_to_dto)
                    .collect(),
            ),
            None => (None, Vec::new(), Vec::new()),
        };

        Ok(GetBacktestResultResponseDto {
            backtest_id: record.backtest_id.to_string(),
            status: status_to_str(record.status).to_string(),
            metrics,
            trades,
            equity_curve,
            error_message: record.error_message,
            completed_at: record.completed_at.map(|t| t.value()),
        })
    }
}
