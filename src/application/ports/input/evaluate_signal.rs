use async_trait::async_trait;

use crate::application::ApplicationError;
use crate::application::dto::{EvaluateSignalRequestDto, EvaluateSignalResponseDto};

#[async_trait]
pub trait EvaluateSignalPort: Send + Sync {
    async fn execute(
        &self,
        request: EvaluateSignalRequestDto,
    ) -> Result<EvaluateSignalResponseDto, ApplicationError>;
}
