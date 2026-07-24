use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Versioned envelope wrapping every quantitative event this service
/// publishes. Generic over the payload in application/domain-facing
/// publish calls; at the NATS boundary
/// (`infrastructure::messaging::nats`) it is serialized as
/// `EventEnvelope<serde_json::Value>`.
///
/// Ordering is never guaranteed globally — only logically, per aggregate,
/// via `aggregate_version` and the subject naming scheme
/// (`backtest.{id}.events`, `strategy.{name}.events`,
/// `quant.{instance_id}.events`). Consumers detect duplicate/stale/future/
/// gapped versions using `aggregate_version` + the Inbox Pattern.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventEnvelope<T> {
    pub event_id: Uuid,
    pub event_type: String,
    pub event_version: u32,
    pub aggregate_id: String,
    pub aggregate_type: String,
    pub aggregate_version: u64,
    pub correlation_id: Option<Uuid>,
    pub causation_id: Option<Uuid>,
    pub idempotency_key: String,
    pub occurred_at: DateTime<Utc>,
    pub producer: String,
    pub payload: T,
}

impl<T> EventEnvelope<T> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        event_type: impl Into<String>,
        event_version: u32,
        aggregate_id: impl Into<String>,
        aggregate_type: impl Into<String>,
        aggregate_version: u64,
        idempotency_key: impl Into<String>,
        occurred_at: DateTime<Utc>,
        payload: T,
    ) -> Self {
        Self {
            event_id: Uuid::new_v4(),
            event_type: event_type.into(),
            event_version,
            aggregate_id: aggregate_id.into(),
            aggregate_type: aggregate_type.into(),
            aggregate_version,
            correlation_id: None,
            causation_id: None,
            idempotency_key: idempotency_key.into(),
            occurred_at,
            producer: "quant-engine".to_string(),
            payload,
        }
    }

    pub fn with_correlation(mut self, correlation_id: Uuid) -> Self {
        self.correlation_id = Some(correlation_id);
        self
    }

    pub fn with_causation(mut self, causation_id: Uuid) -> Self {
        self.causation_id = Some(causation_id);
        self
    }

    /// The versioned NATS subject this event belongs on, per aggregate
    /// type, under the given stream prefix (`config::nats::stream_prefix`,
    /// `"quant"` by default — see `NatsEventBus`, the only production
    /// caller, which threads the configured prefix through here rather
    /// than assuming a hardcoded one).
    pub fn subject_with_prefix(&self, prefix: &str) -> String {
        format!(
            "{prefix}.{}.{}.events",
            self.aggregate_type, self.aggregate_id
        )
    }

    /// [`subject_with_prefix`](Self::subject_with_prefix) with this
    /// crate's default prefix (`"quant"`) — a convenience for tests and
    /// anywhere else the default is known to apply.
    pub fn subject(&self) -> String {
        self.subject_with_prefix("quant")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subject_includes_aggregate_type_and_id() {
        let env = EventEnvelope::new(
            "BacktestCompleted",
            1,
            "bt-123",
            "backtest",
            4,
            "bt-123-completed-4",
            Utc::now(),
            serde_json::json!({}),
        );
        assert_eq!(env.subject(), "quant.backtest.bt-123.events");
    }
}
