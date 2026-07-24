use async_trait::async_trait;

use crate::application::ports::output::{EventBus, EventBusError};
use crate::contracts::events::EventEnvelope;

/// Publishes to JetStream (not core NATS pub/sub) so events are
/// durable and redeliverable — required for the Inbox Pattern on the
/// consumer side. `idempotency_key` is sent as the JetStream message-id
/// header, which gives publish-side deduplication for free (a retried
/// publish with the same key within the stream's dedup window is a
/// no-op, not a duplicate).
pub struct NatsEventBus {
    context: async_nats::jetstream::Context,
    /// `config::nats::stream_prefix` — must match the prefix the stream
    /// was provisioned with (`jetstream::get_or_create_stream`) or every
    /// publish fails with "no stream found for given subject".
    stream_prefix: String,
}

impl NatsEventBus {
    pub fn new(context: async_nats::jetstream::Context, stream_prefix: impl Into<String>) -> Self {
        Self {
            context,
            stream_prefix: stream_prefix.into(),
        }
    }
}

#[async_trait]
impl EventBus for NatsEventBus {
    async fn publish(&self, event: EventEnvelope<serde_json::Value>) -> Result<(), EventBusError> {
        let subject = event.subject_with_prefix(&self.stream_prefix);
        let idempotency_key = event.idempotency_key.clone();
        let payload = serde_json::to_vec(&event)
            .map_err(|err| EventBusError::PublishFailed(err.to_string()))?;

        let mut headers = async_nats::HeaderMap::new();
        headers.insert("Nats-Msg-Id", idempotency_key.as_str());

        let ack = self
            .context
            .publish_with_headers(subject, headers, payload.into())
            .await
            .map_err(|err| EventBusError::Unavailable(err.to_string()))?;
        ack.await
            .map_err(|err| EventBusError::PublishFailed(err.to_string()))?;
        Ok(())
    }
}
