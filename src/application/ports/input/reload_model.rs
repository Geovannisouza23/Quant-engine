use async_trait::async_trait;

use crate::application::ApplicationError;
use crate::application::dto::{ReloadApprovedModelRequestDto, ReloadApprovedModelResponseDto};

#[async_trait]
pub trait ReloadModelPort: Send + Sync {
    async fn execute(
        &self,
        request: ReloadApprovedModelRequestDto,
    ) -> Result<ReloadApprovedModelResponseDto, ApplicationError>;
}
