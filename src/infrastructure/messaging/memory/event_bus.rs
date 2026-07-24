use std::sync::Mutex;

use async_trait::async_trait;
use tokio::sync::broadcast;

use crate::application::ports::output::{EventBus, EventBusError};
use crate::contracts::events::EventEnvelope;

/// In-process fan-out event bus — mirrors trading-core's
/// `internal/infrastructure/external/messaging/memory` almost exactly.
/// Used for the `test`/`development` config profiles and for local
/// iteration with zero external dependencies; `infrastructure::
/// messaging::nats` is the real, distributed implementation.
pub struct MemoryEventBus {
    sender: broadcast::Sender<EventEnvelope<serde_json::Value>>,
    published: Mutex<Vec<EventEnvelope<serde_json::Value>>>,
}

impl MemoryEventBus {
    pub fn new(capacity: usize) -> Self {
        let (sender, _receiver) = broadcast::channel(capacity.max(1));
        Self {
            sender,
            published: Mutex::new(Vec::new()),
        }
    }

    /// Subscribes to future published events — used by in-process
    /// bridges (e.g. a `StreamBacktestProgress` handler that wants to
    /// observe `BacktestProgressUpdated` without polling a repository).
    pub fn subscribe(&self) -> broadcast::Receiver<EventEnvelope<serde_json::Value>> {
        self.sender.subscribe()
    }

    /// Every event published so far, in publish order — primarily for
    /// tests asserting "this use case published exactly these events."
    pub fn published(&self) -> Vec<EventEnvelope<serde_json::Value>> {
        self.published
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }
}

impl Default for MemoryEventBus {
    fn default() -> Self {
        Self::new(1024)
    }
}

#[async_trait]
impl EventBus for MemoryEventBus {
    async fn publish(&self, event: EventEnvelope<serde_json::Value>) -> Result<(), EventBusError> {
        if let Ok(mut guard) = self.published.lock() {
            guard.push(event.clone());
        }
        // No active subscriber is not an error for a fan-out bus — the
        // event was still durably recorded in `published`.
        let _ = self.sender.send(event);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;

    #[tokio::test]
    async fn publish_records_the_event() {
        let bus = MemoryEventBus::default();
        let event = EventEnvelope::new(
            "Test",
            1,
            "agg-1",
            "test",
            1,
            "agg-1-test-1",
            Utc::now(),
            serde_json::json!({"a": 1}),
        );
        bus.publish(event).await.unwrap();
        assert_eq!(bus.published().len(), 1);
    }

    #[tokio::test]
    async fn subscriber_receives_published_events() {
        let bus = MemoryEventBus::default();
        let mut receiver = bus.subscribe();
        let event = EventEnvelope::new(
            "Test",
            1,
            "agg-1",
            "test",
            1,
            "agg-1-test-1",
            Utc::now(),
            serde_json::json!({}),
        );
        bus.publish(event.clone()).await.unwrap();
        let received = receiver.recv().await.unwrap();
        assert_eq!(received.event_id, event.event_id);
    }
}
