use thiserror::Error;

#[derive(Debug, Error)]
pub enum NatsClientError {
    #[error("failed to connect to NATS at {url}: {source}")]
    Connect {
        url: String,
        source: async_nats::ConnectError,
    },
}

/// Connects to NATS with the crate's default retry/backoff behavior
/// (`async_nats::connect` reconnects transparently on transient
/// disconnects — callers don't need to wrap this in their own retry
/// loop). The only place `async_nats::Client` is constructed in the
/// crate.
pub async fn connect(url: &str) -> Result<async_nats::Client, NatsClientError> {
    async_nats::connect(url)
        .await
        .map_err(|source| NatsClientError::Connect {
            url: url.to_string(),
            source,
        })
}
