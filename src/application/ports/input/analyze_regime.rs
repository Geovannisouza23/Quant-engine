use async_trait::async_trait;

use crate::application::ApplicationError;
use crate::application::dto::{AnalyzeMarketRegimeRequestDto, AnalyzeMarketRegimeResponseDto};

#[async_trait]
pub trait AnalyzeRegimePort: Send + Sync {
    async fn execute(
        &self,
        request: AnalyzeMarketRegimeRequestDto,
    ) -> Result<AnalyzeMarketRegimeResponseDto, ApplicationError>;
}
