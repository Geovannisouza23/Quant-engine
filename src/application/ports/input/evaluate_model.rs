use async_trait::async_trait;

use crate::application::ApplicationError;
use crate::application::dto::{EvaluateModelRequestDto, EvaluateModelResponseDto};

#[async_trait]
pub trait EvaluateModelPort: Send + Sync {
    async fn execute(
        &self,
        request: EvaluateModelRequestDto,
    ) -> Result<EvaluateModelResponseDto, ApplicationError>;
}
