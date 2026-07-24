use async_trait::async_trait;

use crate::application::ApplicationError;
use crate::application::dto::{RunBacktestRequestDto, RunBacktestResponseDto};

/// Submits a backtest job and returns immediately with a `backtest_id` —
/// the actual run happens out-of-band (published as `BacktestRequested`,
/// picked up by `quant-backtest-worker`). `GetBacktestResult`/
/// `StreamBacktestProgress` poll/subscribe separately, via
/// `application::query`.
#[async_trait]
pub trait RunBacktestPort: Send + Sync {
    async fn execute(
        &self,
        request: RunBacktestRequestDto,
    ) -> Result<RunBacktestResponseDto, ApplicationError>;
}
