use std::time::Duration;

use redis::AsyncCommands;
use redis::aio::ConnectionManager;
use redis::{ExistenceCheck, SetExpiry, SetOptions};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum RedisDedupError {
    #[error("failed to connect to Redis at {url}: {source}")]
    Connect {
        url: String,
        source: redis::RedisError,
    },
    #[error("redis command failed: {0}")]
    Command(#[from] redis::RedisError),
}

/// Optional, cross-process/cross-restart extension of the NATS `Inbox`
/// Pattern — see `infrastructure::messaging::nats::consumer::Inbox`,
/// which already dedups within one process via `moka` but documents
/// that it "does not survive restart, is not shared between the four
/// binaries". This closes that specific gap for the two real inbound
/// consumers (`decision_outcome_received`, `model_approved`): every
/// consumer instance claims the same Redis key before handling a given
/// `idempotency_key`, so only the first claimant across all four
/// binaries actually runs the handler.
///
/// Deliberately its own key namespace (`quant-engine:inbox:*`), not
/// trading-core's `nats-publish:*` producer-side dedup guard — reusing
/// that key here would make every inbound message look like a
/// duplicate, since trading-core's `Reserve` call already claims it
/// moments before publishing.
#[derive(Clone)]
pub struct RedisDedupStore {
    manager: ConnectionManager,
}

const KEY_PREFIX: &str = "quant-engine:inbox:";

impl RedisDedupStore {
    pub async fn connect(url: &str) -> Result<Self, RedisDedupError> {
        let client = redis::Client::open(url).map_err(|source| RedisDedupError::Connect {
            url: url.to_string(),
            source,
        })?;
        let manager =
            client
                .get_connection_manager()
                .await
                .map_err(|source| RedisDedupError::Connect {
                    url: url.to_string(),
                    source,
                })?;
        Ok(Self { manager })
    }

    /// Atomically claims `idempotency_key` for `ttl` (`SET ... NX EX`).
    /// `Ok(true)` means this call is the first claimant — the handler
    /// should run. `Ok(false)` means some consumer instance (this one or
    /// one of the other three binaries) already claimed it — the caller
    /// treats this exactly like a moka-detected duplicate: skip the
    /// handler, still ack the message.
    pub async fn try_claim(
        &self,
        idempotency_key: &str,
        ttl: Duration,
    ) -> Result<bool, RedisDedupError> {
        let mut conn = self.manager.clone();
        let options = SetOptions::default()
            .conditional_set(ExistenceCheck::NX)
            .with_expiration(SetExpiry::EX(ttl.as_secs().max(1)));
        let claimed: Option<String> = conn
            .set_options(format!("{KEY_PREFIX}{idempotency_key}"), 1, options)
            .await?;
        Ok(claimed.is_some())
    }
}
