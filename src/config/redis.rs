use serde::Deserialize;

/// Redis backs a cross-process/cross-restart extension of the `Inbox`
/// Pattern for the two NATS consumers (`decision_outcome_received`,
/// `model_approved`) — see `infrastructure::messaging::nats::consumer`.
/// Same optional-by-default philosophy as `NatsConfig`/`DatabaseConfig`:
/// unreachable Redis degrades dedup to the in-process `moka` cache only
/// (the pre-existing behavior), it never blocks consumer startup or
/// message processing.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct RedisConfig {
    pub url: String,
    pub required: bool,
}

impl Default for RedisConfig {
    fn default() -> Self {
        Self {
            url: "redis://localhost:6379".to_string(),
            required: false,
        }
    }
}
