use std::sync::Arc;

use crate::application::ApplicationError;
use crate::application::dto::{GetFeatureSchemaRequestDto, GetFeatureSchemaResponseDto};
use crate::application::mapper::feature_mapper::feature_schema_set_to_dto;
use crate::domain::feature::{FeatureSchemaRegistry, FeatureVersion};

pub struct GetFeatureSchemaQuery {
    registry: Arc<FeatureSchemaRegistry>,
}

impl GetFeatureSchemaQuery {
    pub fn new(registry: Arc<FeatureSchemaRegistry>) -> Self {
        Self { registry }
    }

    pub async fn execute(
        &self,
        request: GetFeatureSchemaRequestDto,
    ) -> Result<GetFeatureSchemaResponseDto, ApplicationError> {
        let schema_set = match request.schema_version {
            Some(version) => {
                let version = FeatureVersion::new(&version)?;
                self.registry.get(&version).ok_or_else(|| {
                    ApplicationError::NotFound(format!("feature schema {version}"))
                })?
            }
            None => self.registry.current_schema().ok_or_else(|| {
                ApplicationError::NotFound("no current feature schema registered".to_string())
            })?,
        };
        Ok(GetFeatureSchemaResponseDto {
            schema_version: schema_set.version.to_string(),
            features: feature_schema_set_to_dto(schema_set),
        })
    }
}
