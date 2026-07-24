use async_trait::async_trait;

use crate::application::ApplicationError;
use crate::application::dto::{ExportDatasetRequestDto, ExportDatasetResponseDto};

#[async_trait]
pub trait ExportDatasetPort: Send + Sync {
    async fn execute(
        &self,
        request: ExportDatasetRequestDto,
    ) -> Result<ExportDatasetResponseDto, ApplicationError>;
}
