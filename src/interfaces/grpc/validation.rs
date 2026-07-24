//! Cheap, transport-level request guards applied before a request is
//! even parsed into a DTO. Deep validation (is this symbol known, is
//! this decimal string well-formed, ...) stays where it already lives —
//! `domain` constructors and `application::mapper` — this module only
//! rejects requests that are cheap to reject and expensive to let
//! through (an oversized candle payload) or meaningless to process
//! further (a blank required identifier).

use tonic::Status;

pub fn require_non_empty(field: &'static str, value: &str) -> Result<(), Status> {
    if value.trim().is_empty() {
        return Err(Status::invalid_argument(format!(
            "{field} must not be empty"
        )));
    }
    Ok(())
}

/// Rejects a candle payload before it's parsed/allocated into domain
/// types — the realtime RPCs (`EvaluateSignal`, `CalculateFeatures`,
/// `AnalyzeMarketRegime`) never go through `ResourceScheduler`, so this
/// is their only guard against an accidentally (or maliciously) huge
/// request.
pub fn require_candle_count_within_limit(count: usize, max: usize) -> Result<(), Status> {
    if count > max {
        return Err(Status::invalid_argument(format!(
            "request has {count} candles, exceeding the configured limit of {max}"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_blank_and_whitespace_only_values() {
        assert!(require_non_empty("symbol", "").is_err());
        assert!(require_non_empty("symbol", "   ").is_err());
        assert!(require_non_empty("symbol", "BTCUSDT").is_ok());
    }

    #[test]
    fn rejects_candle_counts_above_the_limit() {
        assert!(require_candle_count_within_limit(101, 100).is_err());
        assert!(require_candle_count_within_limit(100, 100).is_ok());
    }
}
