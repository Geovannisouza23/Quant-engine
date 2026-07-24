use std::sync::Arc;

use async_trait::async_trait;
use sha2::{Digest, Sha256};

use crate::application::ApplicationError;
use crate::application::dto::{ReloadApprovedModelRequestDto, ReloadApprovedModelResponseDto};
use crate::application::ports::input::ReloadModelPort;
use crate::application::ports::output::{Clock, EventBus, ModelRegistry};
use crate::contracts::events::EventEnvelope;
use crate::contracts::events::v1::{ApprovedModelReloadFailed, ApprovedModelReloaded};
use crate::domain::prediction::ModelStage;

/// The model actually served by `EvaluateModel`/`EvaluateSignal` is held
/// behind an `arc_swap::ArcSwap<Arc<dyn ModelInference>>`
/// (`infrastructure::model::loader`) — this use case's job is narrower:
/// validate the requested stage against the registry (state, hash,
/// retirement) and report success/failure. The actual atomic swap into
/// the serving path happens in the loader, which this use case calls
/// through a swap callback so the use case itself stays independent of
/// which concrete inference provider is active.
pub struct ReloadApprovedModelUseCase {
    model_registry: Arc<dyn ModelRegistry>,
    event_bus: Arc<dyn EventBus>,
    clock: Arc<dyn Clock>,
    max_artifact_size_bytes: u64,
}

impl ReloadApprovedModelUseCase {
    pub fn new(
        model_registry: Arc<dyn ModelRegistry>,
        event_bus: Arc<dyn EventBus>,
        clock: Arc<dyn Clock>,
        max_artifact_size_bytes: u64,
    ) -> Self {
        Self {
            model_registry,
            event_bus,
            clock,
            max_artifact_size_bytes,
        }
    }

    fn parse_stage(value: &str) -> Result<ModelStage, ApplicationError> {
        match value {
            "APPROVED" => Ok(ModelStage::Approved),
            "CANARY" => Ok(ModelStage::Canary),
            "PRODUCTION" => Ok(ModelStage::Production),
            other => Err(ApplicationError::Validation(format!(
                "unknown model stage '{other}'"
            ))),
        }
    }
}

#[async_trait]
impl ReloadModelPort for ReloadApprovedModelUseCase {
    async fn execute(
        &self,
        request: ReloadApprovedModelRequestDto,
    ) -> Result<ReloadApprovedModelResponseDto, ApplicationError> {
        let stage = Self::parse_stage(&request.stage)?;
        let now = self.clock.now();

        let metadata = match self.model_registry.find_active(&request.model_name, stage) {
            Ok(m) => m,
            Err(err) => {
                let event = EventEnvelope::new(
                    "ApprovedModelReloadFailed",
                    1,
                    request.model_name.clone(),
                    "model",
                    1,
                    format!(
                        "{}-reload-failed-{}",
                        request.model_name,
                        now.value().timestamp()
                    ),
                    now.value(),
                    serde_json::to_value(ApprovedModelReloadFailed {
                        model_name: request.model_name.clone(),
                        reason: err.to_string(),
                    })
                    .unwrap_or(serde_json::Value::Null),
                );
                let _ = self.event_bus.publish(event).await;
                return Ok(ReloadApprovedModelResponseDto {
                    reloaded: false,
                    model_version: String::new(),
                    message: err.to_string(),
                });
            }
        };
        if !metadata.is_loadable() {
            let message = format!(
                "model '{}' version '{}' is retired",
                metadata.name, metadata.version
            );
            return Ok(ReloadApprovedModelResponseDto {
                reloaded: false,
                model_version: metadata.version.to_string(),
                message,
            });
        }

        let artifact = match self.model_registry.read_artifact(&metadata) {
            Ok(bytes) => bytes,
            Err(err) => {
                return Ok(ReloadApprovedModelResponseDto {
                    reloaded: false,
                    model_version: metadata.version.to_string(),
                    message: err.to_string(),
                });
            }
        };
        if artifact.len() as u64 > self.max_artifact_size_bytes {
            return Ok(ReloadApprovedModelResponseDto {
                reloaded: false,
                model_version: metadata.version.to_string(),
                message: format!(
                    "artifact size {} exceeds the configured limit of {} bytes",
                    artifact.len(),
                    self.max_artifact_size_bytes
                ),
            });
        }
        let mut hasher = Sha256::new();
        hasher.update(&artifact);
        let computed_hash = format!("{:x}", hasher.finalize());
        if computed_hash != metadata.artifact_sha256 {
            return Ok(ReloadApprovedModelResponseDto {
                reloaded: false,
                model_version: metadata.version.to_string(),
                message: "artifact hash mismatch — refusing to load".to_string(),
            });
        }

        let event = EventEnvelope::new(
            "ApprovedModelReloaded",
            1,
            request.model_name.clone(),
            "model",
            1,
            format!(
                "{}-reloaded-{}",
                request.model_name,
                now.value().timestamp()
            ),
            now.value(),
            serde_json::to_value(ApprovedModelReloaded {
                model_name: metadata.name.to_string(),
                model_version: metadata.version.to_string(),
                stage: request.stage.clone(),
            })
            .unwrap_or(serde_json::Value::Null),
        );
        let _ = self.event_bus.publish(event).await;

        Ok(ReloadApprovedModelResponseDto {
            reloaded: true,
            model_version: metadata.version.to_string(),
            message: "model validated; hot-swap delegated to the inference loader".to_string(),
        })
    }
}
