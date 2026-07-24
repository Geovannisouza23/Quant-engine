use async_trait::async_trait;

use crate::application::ApplicationError;
use crate::application::dto::{CalculateFeaturesRequestDto, CalculateFeaturesResponseDto};

#[async_trait]
pub trait CalculateFeaturesPort: Send + Sync {
    async fn execute(
        &self,
        request: CalculateFeaturesRequestDto,
    ) -> Result<CalculateFeaturesResponseDto, ApplicationError>;
}
