use std::sync::Arc;

use futures::future::BoxFuture;
use serde::Deserialize;

use crate::application::dto::ReloadApprovedModelRequestDto;
use crate::application::ports::input::ReloadModelPort;
use crate::contracts::events::EventEnvelope;

pub const SUBJECT: &str = "quant.model.approved";
pub const DURABLE_NAME: &str = "quant-engine-model-approved";

/// Async alternative to the synchronous `ReloadApprovedModel` RPC, for a
/// model-governance/approval pipeline that would rather publish a
/// notification than call this service directly. Same target use case
/// (`ReloadModelPort`) and the same read-only-registry safety guarantees
/// — this never promotes a model itself, it only asks the loader to
/// re-check and, if valid, hot-swap the already-approved artifact.
#[derive(Debug, Deserialize)]
struct ModelApprovedPayload {
    model_name: String,
    /// `"APPROVED" | "CANARY" | "PRODUCTION"`
    stage: String,
}

pub fn handler(
    port: Arc<dyn ReloadModelPort>,
) -> impl Fn(EventEnvelope<serde_json::Value>) -> BoxFuture<'static, Result<(), String>>
+ Send
+ Sync
+ 'static {
    move |envelope| {
        let port = port.clone();
        Box::pin(async move {
            let payload: ModelApprovedPayload =
                serde_json::from_value(envelope.payload).map_err(|err| err.to_string())?;
            let request = ReloadApprovedModelRequestDto {
                model_name: payload.model_name,
                stage: payload.stage,
            };
            port.execute(request)
                .await
                .map(|_| ())
                .map_err(|err| err.to_string())
        })
    }
}
