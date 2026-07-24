use std::fmt;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::error::DomainError;

/// Wall-clock instant used throughout the domain. Kept as a thin newtype
/// over `chrono::DateTime<Utc>` rather than the raw type so call sites
/// can't accidentally mix it up with a naive/local time.
///
/// This is the one domain type allowed a narrow, explicit conversion to
/// `prost_types::Timestamp` (via `from_prost`/`to_prost`) — the *field*
/// stored here is never a prost type, only the conversion function
/// signatures mention one, at the crate's mapping boundary.
/// `Serialize`/`Deserialize` are derived for the same narrow
/// Postgres-JSONB-persistence reason documented on `Price`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Timestamp(DateTime<Utc>);

impl Timestamp {
    pub fn new(value: DateTime<Utc>) -> Self {
        Self(value)
    }

    pub fn now() -> Self {
        Self(Utc::now())
    }

    pub fn value(&self) -> DateTime<Utc> {
        self.0
    }

    pub fn from_prost(ts: prost_types::Timestamp) -> Result<Self, DomainError> {
        DateTime::from_timestamp(ts.seconds, ts.nanos.max(0) as u32)
            .map(Self)
            .ok_or_else(|| DomainError::NonFinite {
                value: format!("{ts:?}"),
            })
    }

    pub fn to_prost(self) -> prost_types::Timestamp {
        prost_types::Timestamp {
            seconds: self.0.timestamp(),
            nanos: self.0.timestamp_subsec_nanos() as i32,
        }
    }
}

impl fmt::Display for Timestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0.to_rfc3339())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_through_prost() {
        let original = Timestamp::now();
        let prost_ts = original.to_prost();
        let restored = Timestamp::from_prost(prost_ts).unwrap();
        // Prost `Timestamp` truncates to nanosecond precision, same as
        // `chrono` — no loss expected on this round trip.
        assert_eq!(original, restored);
    }

    #[test]
    fn rejects_out_of_range_prost_timestamp() {
        let bad = prost_types::Timestamp {
            seconds: i64::MAX,
            nanos: 0,
        };
        assert!(Timestamp::from_prost(bad).is_err());
    }
}
