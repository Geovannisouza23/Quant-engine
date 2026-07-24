use async_trait::async_trait;

use crate::application::ApplicationError;
use crate::application::dto::{
    RegisterDecisionOutcomeRequestDto, RegisterDecisionOutcomeResponseDto,
};

#[async_trait]
pub trait RegisterOutcomePort: Send + Sync {
    async fn execute(
        &self,
        request: RegisterDecisionOutcomeRequestDto,
    ) -> Result<RegisterDecisionOutcomeResponseDto, ApplicationError>;
}
