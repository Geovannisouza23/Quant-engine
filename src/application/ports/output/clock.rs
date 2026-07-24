use crate::domain::shared::Timestamp;

/// The one seam between "wall-clock time" and domain/application code —
/// use cases ask a `Clock`, never call `Timestamp::now()`/`Utc::now()`
/// directly, so tests can inject a fixed instant.
/// `infrastructure::clock::SystemClock` is the real implementation.
pub trait Clock: Send + Sync {
    fn now(&self) -> Timestamp;
}
