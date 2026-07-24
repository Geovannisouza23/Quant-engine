use async_trait::async_trait;

use crate::application::ApplicationError;
use crate::application::dto::{ValidateStrategyRequestDto, ValidateStrategyResponseDto};

#[async_trait]
pub trait ValidateStrategyPort: Send + Sync {
    async fn execute(
        &self,
        request: ValidateStrategyRequestDto,
    ) -> Result<ValidateStrategyResponseDto, ApplicationError>;
}
