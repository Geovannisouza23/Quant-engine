use std::collections::HashMap;
use std::sync::Mutex;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionCheck {
    /// Exactly the version expected (`last_seen + 1`, or the first
    /// version ever seen for this aggregate).
    InOrder,
    /// `<= last_seen` — already applied, or older than what's already
    /// applied.
    Stale,
    /// `> last_seen + 1` — one or more intermediate versions were never
    /// observed.
    Gap { missing_from: u64, missing_to: u64 },
}

/// Tracks the highest `aggregate_version` seen per `(aggregate_type,
/// aggregate_id)`, so a consumer can classify each incoming event as
/// in-order, stale (duplicate/old), or gapped — the ordering-by-aggregate
/// guarantee JetStream itself only partially provides (it orders
/// messages *within* a subject, but doesn't tell a consumer whether it
/// missed one entirely, e.g. after a stream's max-age eviction).
#[derive(Default)]
pub struct AggregateVersionTracker {
    last_seen: Mutex<HashMap<String, u64>>,
}

impl AggregateVersionTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn check_and_record(
        &self,
        aggregate_type: &str,
        aggregate_id: &str,
        version: u64,
    ) -> VersionCheck {
        let key = format!("{aggregate_type}:{aggregate_id}");
        let mut guard = match self.last_seen.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        let last = guard.get(&key).copied().unwrap_or(0);

        if version <= last {
            return VersionCheck::Stale;
        }
        if version > last + 1 {
            let result = VersionCheck::Gap {
                missing_from: last + 1,
                missing_to: version - 1,
            };
            guard.insert(key, version);
            return result;
        }
        guard.insert(key, version);
        VersionCheck::InOrder
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_version_is_in_order() {
        let tracker = AggregateVersionTracker::new();
        assert_eq!(
            tracker.check_and_record("backtest", "bt-1", 1),
            VersionCheck::InOrder
        );
    }

    #[test]
    fn duplicate_version_is_stale() {
        let tracker = AggregateVersionTracker::new();
        tracker.check_and_record("backtest", "bt-1", 1);
        assert_eq!(
            tracker.check_and_record("backtest", "bt-1", 1),
            VersionCheck::Stale
        );
    }

    #[test]
    fn skipped_version_is_a_gap() {
        let tracker = AggregateVersionTracker::new();
        tracker.check_and_record("backtest", "bt-1", 1);
        assert_eq!(
            tracker.check_and_record("backtest", "bt-1", 4),
            VersionCheck::Gap {
                missing_from: 2,
                missing_to: 3
            }
        );
    }

    #[test]
    fn different_aggregates_are_tracked_independently() {
        let tracker = AggregateVersionTracker::new();
        tracker.check_and_record("backtest", "bt-1", 5);
        assert_eq!(
            tracker.check_and_record("backtest", "bt-2", 1),
            VersionCheck::InOrder
        );
    }
}
