use crate::domain::shared::Timestamp;

/// A domain-level external event (news, earnings, macro release, ...)
/// fed into a strategy's evaluation context — distinct from
/// `contracts::events::EventEnvelope`, which is this service's own
/// *outbound* integration event. `MarketEvent` is an inbound signal
/// input, never published anywhere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarketEvent {
    event_type: String,
    description: String,
    occurred_at: Timestamp,
    severity: EventSeverity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EventSeverity {
    Low,
    Medium,
    High,
    Critical,
}

impl MarketEvent {
    pub fn new(
        event_type: impl Into<String>,
        description: impl Into<String>,
        occurred_at: Timestamp,
        severity: EventSeverity,
    ) -> Self {
        Self {
            event_type: event_type.into(),
            description: description.into(),
            occurred_at,
            severity,
        }
    }

    pub fn event_type(&self) -> &str {
        &self.event_type
    }
    pub fn description(&self) -> &str {
        &self.description
    }
    pub fn occurred_at(&self) -> Timestamp {
        self.occurred_at
    }
    pub fn severity(&self) -> EventSeverity {
        self.severity
    }
}
