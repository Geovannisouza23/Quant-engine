use async_nats::jetstream::{self, stream::Stream};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum JetStreamError {
    #[error("failed to provision JetStream stream '{name}': {source}")]
    StreamProvisioning {
        name: String,
        source: async_nats::jetstream::context::CreateStreamError,
    },
    #[error("failed to provision JetStream consumer '{name}': {source}")]
    ConsumerProvisioning {
        name: String,
        source: async_nats::jetstream::stream::ConsumerError,
    },
}

/// All of this crate's events publish under `{prefix}.>` — one stream
/// per deployment (`prefix` is `config::nats::stream_prefix`, `"quant"`
/// by default) captures every aggregate's subject
/// (`quant.{aggregate_type}.{aggregate_id}.events`,
/// see `EventEnvelope::subject`) while still preserving per-aggregate
/// ordering, since JetStream orders messages within a subject, not just
/// within a stream.
pub async fn get_or_create_stream(
    context: &jetstream::Context,
    prefix: &str,
) -> Result<Stream, JetStreamError> {
    let name = format!("{}_EVENTS", prefix.to_uppercase());
    context
        .get_or_create_stream(jetstream::stream::Config {
            name: name.clone(),
            subjects: vec![format!("{prefix}.>")],
            retention: jetstream::stream::RetentionPolicy::Limits,
            max_age: std::time::Duration::from_secs(60 * 60 * 24 * 30), // 30 days
            ..Default::default()
        })
        .await
        .map_err(|source| JetStreamError::StreamProvisioning { name, source })
}

/// A durable pull-consumer bound to `stream`, filtered to `filter_subject`
/// (e.g. `quant.backtest.*.events`) — durable so redelivery/at-least-once
/// semantics survive a consumer process restart, which is what the Inbox
/// Pattern (`infrastructure::messaging::nats::consumer`) needs to detect
/// duplicate/gapped delivery against.
pub async fn get_or_create_consumer(
    stream: &Stream,
    durable_name: &str,
    filter_subject: &str,
) -> Result<async_nats::jetstream::consumer::PullConsumer, JetStreamError> {
    stream
        .get_or_create_consumer(
            durable_name,
            jetstream::consumer::pull::Config {
                durable_name: Some(durable_name.to_string()),
                filter_subject: filter_subject.to_string(),
                ack_policy: jetstream::consumer::AckPolicy::Explicit,
                ..Default::default()
            },
        )
        .await
        .map_err(|source| JetStreamError::ConsumerProvisioning {
            name: durable_name.to_string(),
            source,
        })
}
