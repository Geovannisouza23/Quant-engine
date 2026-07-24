use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct NatsConfig {
    pub url: String,
    /// When `false`, an unreachable NATS server degrades readiness but
    /// never fails a synchronous RPC — events publish best-effort.
    pub required: bool,
    pub stream_prefix: String,
    pub connect_timeout_secs: u64,
    pub reconnect_max_attempts: u32,
}

impl Default for NatsConfig {
    fn default() -> Self {
        Self {
            url: "nats://localhost:4222".to_string(),
            required: false,
            stream_prefix: "quant".to_string(),
            connect_timeout_secs: 5,
            reconnect_max_attempts: 10,
        }
    }
}
