use std::sync::Arc;

use crate::application::ApplicationError;
use crate::application::dto::{GetModelMetadataRequestDto, GetModelMetadataResponseDto};
use crate::application::mapper::prediction_mapper::model_metadata_to_dto;
use crate::application::ports::output::ModelRegistry;
use crate::domain::prediction::ModelStage;

pub struct GetModelMetadataQuery {
    model_registry: Arc<dyn ModelRegistry>,
}

impl GetModelMetadataQuery {
    pub fn new(model_registry: Arc<dyn ModelRegistry>) -> Self {
        Self { model_registry }
    }

    pub async fn execute(
        &self,
        request: GetModelMetadataRequestDto,
    ) -> Result<GetModelMetadataResponseDto, ApplicationError> {
        let metadata = match &request.model_version {
            Some(version) => self
                .model_registry
                .list_versions(&request.model_name)
                .map_err(ApplicationError::ModelRegistry)?
                .into_iter()
                .find(|m| m.version.as_str() == version)
                .ok_or_else(|| {
                    ApplicationError::NotFound(format!(
                        "{} version {}",
                        request.model_name, version
                    ))
                })?,
            None => self
                .model_registry
                .find_active(&request.model_name, ModelStage::Production)
                .or_else(|_| {
                    self.model_registry
                        .find_active(&request.model_name, ModelStage::Canary)
                })
                .or_else(|_| {
                    self.model_registry
                        .find_active(&request.model_name, ModelStage::Approved)
                })
                .map_err(ApplicationError::ModelRegistry)?,
        };
        Ok(model_metadata_to_dto(&metadata))
    }
}
