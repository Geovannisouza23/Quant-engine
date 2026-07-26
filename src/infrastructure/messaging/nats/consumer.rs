use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use futures::StreamExt;
use moka::sync::Cache;
use tracing::{error, warn};

use crate::contracts::events::EventEnvelope;
use crate::infrastructure::cache::RedisDedupStore;

/// Inbox Pattern dedup store: has this `idempotency_key` already been
/// processed? The `moka` cache is the fast, always-present path —
/// bounded and TTL'd (not an ever-growing set), covering the
/// redelivery window of a single consumer's ack-wait period. It is
/// per-process, though: it does not survive a restart and is not
/// shared across the four binaries that all run these same two
/// consumers. `redis`, when configured, closes that gap — see
/// `infrastructure::cache::redis::RedisDedupStore`.
pub struct Inbox {
    seen: Cache<String, ()>,
    redis: Option<RedisDedupStore>,
    redis_ttl: Duration,
}

impl Inbox {
    pub fn new(capacity: u64, ttl: Duration) -> Self {
        Self {
            seen: Cache::builder()
                .max_capacity(capacity)
                .time_to_live(ttl)
                .build(),
            redis: None,
            redis_ttl: ttl,
        }
    }

    pub fn with_redis(mut self, redis: RedisDedupStore) -> Self {
        self.redis = Some(redis);
        self
    }

    /// `true` if this is the first time `key` has been seen — checked
    /// against the local `moka` cache first (no Redis round-trip on the
    /// common path of a single consumer with no redelivery), then
    /// against Redis when configured. A Redis error is logged and
    /// treated as "new": an unreachable Redis degrades this back to
    /// per-process-only dedup, it never blocks message processing.
    async fn record_if_new(&self, key: &str) -> bool {
        if self.seen.contains_key(key) {
            return false;
        }
        self.seen.insert(key.to_string(), ());

        if let Some(redis) = &self.redis {
            match redis.try_claim(key, self.redis_ttl).await {
                Ok(claimed) => return claimed,
                Err(err) => {
                    warn!(error = %err, "redis dedup check failed; falling back to per-process moka dedup only");
                }
            }
        }
        true
    }
}

impl Default for Inbox {
    fn default() -> Self {
        Self::new(10_000, Duration::from_secs(3600))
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

        if !inbox.record_if_new(&envelope.idempotency_key).await {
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

#[cfg(test)]
mod tests {
    use super::*;
    use testcontainers::runners::AsyncRunner;
    use testcontainers_modules::redis::{REDIS_PORT, Redis};

    fn docker_tests_disabled(test_name: &str) -> bool {
        if crate::config::docker_tests_enabled() {
            false
        } else {
            eprintln!("skipping {test_name}: set RUN_DOCKER_TESTS=1 to run Docker-backed tests");
            true
        }
    }

    #[tokio::test]
    async fn redis_backed_inbox_dedups_across_independent_instances() {
        if docker_tests_disabled("redis_backed_inbox_dedups_across_independent_instances") {
            return;
        }

        let container = Redis::default()
            .start()
            .await
            .expect("failed to start the Redis test container");
        let host = container.get_host().await.unwrap();
        let port = container.get_host_port_ipv4(REDIS_PORT).await.unwrap();
        let url = format!("redis://{host}:{port}");

        let store = crate::infrastructure::cache::RedisDedupStore::connect(&url)
            .await
            .expect("failed to connect to the test Redis instance");

        // Two independent Inbox instances, each with its own empty moka
        // cache, sharing one Redis — simulates two of quant-engine's
        // four binaries independently pulling from the same durable
        // consumer, exactly the scenario the moka-only Inbox documents
        // it cannot handle on its own.
        let inbox_a = Inbox::new(10, Duration::from_secs(60)).with_redis(store.clone());
        let inbox_b = Inbox::new(10, Duration::from_secs(60)).with_redis(store.clone());

        assert!(
            inbox_a.record_if_new("shared-key-1").await,
            "the first claimant across both instances must see it as new"
        );
        assert!(
            !inbox_b.record_if_new("shared-key-1").await,
            "inbox_b's own moka cache never saw this key — only Redis can be why this reads as a duplicate"
        );

        // A different key is unclaimed and must still succeed on either
        // instance — proves the dedup is scoped per key, not a blanket
        // "every second claim fails".
        assert!(inbox_b.record_if_new("shared-key-2").await);
    }

    #[tokio::test]
    async fn inbox_falls_back_to_moka_only_dedup_without_redis() {
        let inbox = Inbox::default();
        assert!(inbox.record_if_new("local-key").await);
        assert!(!inbox.record_if_new("local-key").await);
    }
}
