use async_trait::async_trait;

use crate::domain::market::{Candle, Symbol, Timeframe};
use crate::domain::shared::Timestamp;

/// A bounded, in-process cache of recently-seen candles per
/// (symbol, timeframe) — built up from whatever candles
/// `EvaluateSignal` is called with (the live feed calls it on every
/// closed candle, not just when a signal fires), so it costs no new
/// gRPC surface. Its only consumer today is
/// `application::usecase::label_pending_decisions`, which needs
/// forward price action to compute a label — market data that was
/// never persisted anywhere else in this crate.
///
/// Deliberately infallible: this is a bounded cache, not a durability
/// boundary (unlike `DecisionRepository`, which is documented as
/// needing eventual Postgres backing). A cold cache or an evicted
/// range just means "not enough data yet" to whoever queries it, the
/// same as an empty repository — never an error to propagate.
#[async_trait]
pub trait CandleHistory: Send + Sync {
    /// Merges `candles` into the stored history for (symbol, timeframe):
    /// dedups by `open_time` (last write wins), keeps the series sorted
    /// ascending, and trims from the front once the configured
    /// per-key capacity is exceeded.
    async fn record(&self, symbol: &Symbol, timeframe: Timeframe, candles: &[Candle]);

    /// Every stored candle for (symbol, timeframe) whose `close_time`
    /// falls in `[start, end)`. An empty result means "no data in that
    /// range" — including "this key was never recorded" — not an
    /// error.
    async fn range(
        &self,
        symbol: &Symbol,
        timeframe: Timeframe,
        start: Timestamp,
        end: Timestamp,
    ) -> Vec<Candle>;
}
