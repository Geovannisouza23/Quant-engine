use async_trait::async_trait;
use thiserror::Error;

use crate::contracts::events::EventEnvelope;

#[derive(Debug, Error)]
pub enum EventBusError {
    #[error("failed to publish event: {0}")]
    PublishFailed(String),
    #[error("event bus unavailable: {0}")]
    Unavailable(String),
}

/// The application never talks to NATS directly — every quantitative
/// event publish call goes through this port.
/// `infrastructure::messaging::{memory,nats}` implement it.
///
/// Publishing is always best-effort from the use case's point of view: a
/// failed `publish` after an RPC's own result is already decided must
/// never turn a successful `EvaluateSignal` into a failed one. Use cases
/// log and move on rather than propagating this error to the caller.
#[async_trait]
pub trait EventBus: Send + Sync {
    async fn publish(&self, event: EventEnvelope<serde_json::Value>) -> Result<(), EventBusError>;
}
