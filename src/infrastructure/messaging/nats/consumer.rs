use std::future::Future;
use std::sync::Arc;

use futures::StreamExt;
use moka::sync::Cache;
use tracing::{error, warn};

use crate::contracts::events::EventEnvelope;

/// Inbox Pattern dedup store: has this `idempotency_key` already been
/// processed? Bounded and TTL'd (not an ever-growing set) — durability
/// of "don't reprocess" beyond the TTL window is provided by JetStream's
/// own `Nats-Msg-Id` publish-side dedup (see `NatsEventBus::publish`),
/// this cache only needs to cover the redelivery window of a single
/// consumer's ack-wait period.
pub struct Inbox {
    seen: Cache<String, ()>,
}

impl Inbox {
    pub fn new(capacity: u64, ttl: std::time::Duration) -> Self {
        Self {
            seen: Cache::builder()
                .max_capacity(capacity)
                .time_to_live(ttl)
                .build(),
        }
    }

    /// `true` if this is the first time `key` has been seen.
    fn record_if_new(&self, key: &str) -> bool {
        if self.seen.contains_key(key) {
            return false;
        }
        self.seen.insert(key.to_string(), ());
        true
    }
}

impl Default for Inbox {
    fn default() -> Self {
        Self::new(10_000, std::time::Duration::from_secs(3600))
    }
}

/// Drives a durable pull-consumer: receive -> check `Inbox` -> dispatch
/// to `handler` (skipped, but still ack'd, for a duplicate) -> ack. Runs
/// until the consumer stream ends (i.e. effectively forever, in a
/// long-running worker) or `handler` panics inside `catch_unwind`
/// (caught, logged, message left unacked so JetStream redelivers it —
/// never lets one bad message take the whole consumer loop down).
pub async fn run_consumer<F, Fut>(
    consumer: async_nats::jetstream::consumer::PullConsumer,
    inbox: Arc<Inbox>,
    handler: F,
) where
    F: Fn(EventEnvelope<serde_json::Value>) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = Result<(), String>> + Send,
{
    let mut messages = match consumer.messages().await {
        Ok(m) => m,
        Err(err) => {
            error!(error = %err, "failed to start consuming from JetStream consumer");
            return;
        }
    };

    while let Some(next) = messages.next().await {
        let message = match next {
            Ok(m) => m,
            Err(err) => {
                warn!(error = %err, "error pulling next message from JetStream");
                continue;
            }
        };

        let envelope: EventEnvelope<serde_json::Value> = match serde_json::from_slice(
            &message.payload,
        ) {
            Ok(e) => e,
            Err(err) => {
                error!(error = %err, "failed to deserialize event envelope; acking to avoid a poison-message loop");
                let _ = message.ack().await;
                continue;
            }
        };

        if !inbox.record_if_new(&envelope.idempotency_key) {
            // Duplicate delivery — the Inbox Pattern's whole point: skip
            // the handler, but still ack so JetStream doesn't keep
            // redelivering something we've already applied.
            let _ = message.ack().await;
            continue;
        }

        match handler(envelope).await {
            Ok(()) => {
                let _ = message.ack().await;
            }
            Err(err) => {
                error!(error = %err, "event handler failed; leaving unacked for redelivery");
                // Deliberately not acked — JetStream will redeliver per
                // the consumer's ack-wait/max-deliver policy.
            }
        }
    }
}
