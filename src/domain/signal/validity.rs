use crate::domain::market::Timeframe;
use crate::domain::shared::Timestamp;

/// How many multiples of a timeframe's own bar duration a signal stays
/// valid for before the Trading Core should treat it as stale. A signal
/// computed off a 1h candle is meaningfully different from one off a 1m
/// candle staying "fresh" for the same wall-clock duration, so validity
/// is expressed relative to the timeframe, not as a fixed constant.
const VALIDITY_MULTIPLE: i32 = 2;

/// `created_at + timeframe.duration() * VALIDITY_MULTIPLE` — a pure
/// function of when the signal was created and what timeframe it was
/// computed from.
pub fn valid_until(created_at: Timestamp, timeframe: Timeframe) -> Timestamp {
    Timestamp::new(created_at.value() + timeframe.duration() * VALIDITY_MULTIPLE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validity_extends_beyond_creation() {
        let created = Timestamp::now();
        let expiry = valid_until(created, Timeframe::M5);
        assert!(expiry.value() > created.value());
    }

    #[test]
    fn longer_timeframe_yields_longer_validity_window() {
        let created = Timestamp::now();
        let short = valid_until(created, Timeframe::M1);
        let long = valid_until(created, Timeframe::D1);
        assert!(long.value() > short.value());
    }
}
