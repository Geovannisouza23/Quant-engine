use async_trait::async_trait;

use crate::application::ApplicationError;
use crate::application::dto::{RunOptimizationRequestDto, RunOptimizationResponseDto};

#[async_trait]
pub trait RunOptimizationPort: Send + Sync {
    async fn execute(
        &self,
        request: RunOptimizationRequestDto,
    ) -> Result<RunOptimizationResponseDto, ApplicationError>;
}
