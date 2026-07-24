use chrono::Duration;

use super::market_event::{EventSeverity, MarketEvent};
use crate::domain::shared::Timestamp;

/// A blackout-window policy: no new signal should be generated within
/// `blackout_before`/`blackout_after` of a `MarketEvent` at or above
/// `minimum_severity`. A pure predicate — strategies and the ensemble
/// consult it, it never blocks anything by itself.
#[derive(Debug, Clone, Copy)]
pub struct EventRestriction {
    pub blackout_before: Duration,
    pub blackout_after: Duration,
    pub minimum_severity: EventSeverity,
}

impl EventRestriction {
    pub fn is_blackout(&self, now: Timestamp, event: &MarketEvent) -> bool {
        if event.severity() < self.minimum_severity {
            return false;
        }
        let window_start = event.occurred_at().value() - self.blackout_before;
        let window_end = event.occurred_at().value() + self.blackout_after;
        now.value() >= window_start && now.value() <= window_end
    }

    pub fn any_blackout(&self, now: Timestamp, events: &[MarketEvent]) -> bool {
        events.iter().any(|event| self.is_blackout(now, event))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ts(secs: i64) -> Timestamp {
        Timestamp::new(chrono::DateTime::from_timestamp(secs, 0).unwrap())
    }

    #[test]
    fn blackout_window_brackets_the_event() {
        let restriction = EventRestriction {
            blackout_before: Duration::minutes(5),
            blackout_after: Duration::minutes(5),
            minimum_severity: EventSeverity::High,
        };
        let event = MarketEvent::new("cpi_release", "CPI print", ts(1000), EventSeverity::High);
        assert!(restriction.is_blackout(ts(1000), &event));
        assert!(restriction.is_blackout(ts(1000 - 200), &event));
        assert!(!restriction.is_blackout(ts(1000 - 400), &event));
    }

    #[test]
    fn severity_below_minimum_never_blacks_out() {
        let restriction = EventRestriction {
            blackout_before: Duration::minutes(5),
            blackout_after: Duration::minutes(5),
            minimum_severity: EventSeverity::Critical,
        };
        let event = MarketEvent::new("minor_headline", "noise", ts(1000), EventSeverity::Low);
        assert!(!restriction.is_blackout(ts(1000), &event));
    }
}
