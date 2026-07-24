use crate::application::ports::output::Clock;
use crate::domain::shared::Timestamp;

/// The only place `Timestamp::now()` (ultimately `chrono::Utc::now()`) is
/// called in a production wiring path — everywhere else asks a `Clock`.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Timestamp {
        Timestamp::now()
    }
}
