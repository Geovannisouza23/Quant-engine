use std::fmt;

use chrono::Duration;

use crate::domain::shared::DomainError;

/// A closed set of supported candle timeframes. Closed (not a free-form
/// string) so gap detection (`CandleSeries`) can compute an expected
/// inter-candle spacing without parsing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Timeframe {
    M1,
    M5,
    M15,
    M30,
    H1,
    H4,
    D1,
}

impl Timeframe {
    pub fn parse(value: &str) -> Result<Self, DomainError> {
        match value.trim() {
            "1m" => Ok(Self::M1),
            "5m" => Ok(Self::M5),
            "15m" => Ok(Self::M15),
            "30m" => Ok(Self::M30),
            "1h" => Ok(Self::H1),
            "4h" => Ok(Self::H4),
            "1d" => Ok(Self::D1),
            other => Err(DomainError::InvalidTimeframe {
                value: other.to_string(),
            }),
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::M1 => "1m",
            Self::M5 => "5m",
            Self::M15 => "15m",
            Self::M30 => "30m",
            Self::H1 => "1h",
            Self::H4 => "4h",
            Self::D1 => "1d",
        }
    }

    /// The nominal spacing between two consecutive closed candles at this
    /// timeframe — the unit gap detection (`CandleSeries`) measures
    /// against.
    pub fn duration(&self) -> Duration {
        match self {
            Self::M1 => Duration::minutes(1),
            Self::M5 => Duration::minutes(5),
            Self::M15 => Duration::minutes(15),
            Self::M30 => Duration::minutes(30),
            Self::H1 => Duration::hours(1),
            Self::H4 => Duration::hours(4),
            Self::D1 => Duration::days(1),
        }
    }
}

impl fmt::Display for Timeframe {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_supported_values() {
        for raw in ["1m", "5m", "15m", "30m", "1h", "4h", "1d"] {
            assert_eq!(Timeframe::parse(raw).unwrap().as_str(), raw);
        }
    }

    #[test]
    fn rejects_unsupported_value() {
        assert!(Timeframe::parse("3m").is_err());
    }

    #[test]
    fn duration_is_monotonic_with_granularity() {
        assert!(Timeframe::M1.duration() < Timeframe::H1.duration());
        assert!(Timeframe::H1.duration() < Timeframe::D1.duration());
    }
}
