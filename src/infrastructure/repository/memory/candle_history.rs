use std::collections::HashMap;
use std::sync::Mutex;

use async_trait::async_trait;

use crate::application::ports::output::CandleHistory;
use crate::domain::market::{Candle, Symbol, Timeframe};
use crate::domain::shared::Timestamp;

/// In-memory `CandleHistory` — the only implementation this crate has
/// or needs (see the port's own doc comment: it is deliberately not a
/// durability boundary). Bounded per (symbol, timeframe) key at
/// `capacity` candles, oldest evicted first.
pub struct InMemoryCandleHistory {
    capacity: usize,
    by_key: Mutex<HashMap<(Symbol, Timeframe), Vec<Candle>>>,
}

impl InMemoryCandleHistory {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            by_key: Mutex::new(HashMap::new()),
        }
    }
}

#[async_trait]
impl CandleHistory for InMemoryCandleHistory {
    async fn record(&self, symbol: &Symbol, timeframe: Timeframe, candles: &[Candle]) {
        if candles.is_empty() {
            return;
        }
        let mut guard = self
            .by_key
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let series = guard.entry((symbol.clone(), timeframe)).or_default();
        for candle in candles {
            match series
                .binary_search_by_key(&candle.open_time().value(), |c| c.open_time().value())
            {
                Ok(index) => series[index] = candle.clone(),
                Err(index) => series.insert(index, candle.clone()),
            }
        }
        if series.len() > self.capacity {
            let excess = series.len() - self.capacity;
            series.drain(0..excess);
        }
    }

    async fn range(
        &self,
        symbol: &Symbol,
        timeframe: Timeframe,
        start: Timestamp,
        end: Timestamp,
    ) -> Vec<Candle> {
        let guard = self
            .by_key
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(series) = guard.get(&(symbol.clone(), timeframe)) else {
            return Vec::new();
        };
        series
            .iter()
            .filter(|c| {
                c.close_time().value() >= start.value() && c.close_time().value() < end.value()
            })
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use chrono::DateTime;
    use rust_decimal::Decimal;
    use rust_decimal_macros::dec;

    use super::*;
    use crate::domain::shared::Quantity;

    fn candle(symbol: &Symbol, timeframe: Timeframe, minute: i64, close: Decimal) -> Candle {
        let open_time = Timestamp::new(DateTime::from_timestamp(minute * 60, 0).unwrap());
        let close_time = Timestamp::new(DateTime::from_timestamp((minute + 1) * 60, 0).unwrap());
        Candle::new(
            symbol.clone(),
            timeframe,
            open_time,
            close_time,
            crate::domain::shared::Price::new(close).unwrap(),
            crate::domain::shared::Price::new(close + dec!(1)).unwrap(),
            crate::domain::shared::Price::new(close - dec!(1)).unwrap(),
            crate::domain::shared::Price::new(close).unwrap(),
            Quantity::new(dec!(1)).unwrap(),
            true,
        )
        .unwrap()
    }

    #[tokio::test]
    async fn record_dedups_by_open_time_last_write_wins() {
        let history = InMemoryCandleHistory::new(100);
        let symbol = Symbol::new("BTCUSDT").unwrap();
        let first = candle(&symbol, Timeframe::M1, 0, dec!(100));
        let updated = candle(&symbol, Timeframe::M1, 0, dec!(200));
        history.record(&symbol, Timeframe::M1, &[first]).await;
        history.record(&symbol, Timeframe::M1, &[updated]).await;

        let start = Timestamp::new(DateTime::from_timestamp(0, 0).unwrap());
        let end = Timestamp::new(DateTime::from_timestamp(120, 0).unwrap());
        let stored = history.range(&symbol, Timeframe::M1, start, end).await;
        assert_eq!(stored.len(), 1);
        assert_eq!(stored[0].close().value(), dec!(200));
    }

    #[tokio::test]
    async fn record_trims_to_capacity_keeping_the_newest() {
        let history = InMemoryCandleHistory::new(3);
        let symbol = Symbol::new("BTCUSDT").unwrap();
        for minute in 0..5 {
            let c = candle(&symbol, Timeframe::M1, minute, dec!(100));
            history.record(&symbol, Timeframe::M1, &[c]).await;
        }
        let start = Timestamp::new(DateTime::from_timestamp(0, 0).unwrap());
        let end = Timestamp::new(DateTime::from_timestamp(3600, 0).unwrap());
        let stored = history.range(&symbol, Timeframe::M1, start, end).await;
        assert_eq!(stored.len(), 3);
        // oldest three (minutes 0,1) evicted — minutes 2,3,4 remain.
        assert_eq!(stored[0].open_time().value().timestamp(), 2 * 60);
    }

    #[tokio::test]
    async fn range_filters_by_close_time_half_open_interval() {
        let history = InMemoryCandleHistory::new(100);
        let symbol = Symbol::new("BTCUSDT").unwrap();
        for minute in 0..10 {
            let c = candle(&symbol, Timeframe::M1, minute, dec!(100));
            history.record(&symbol, Timeframe::M1, &[c]).await;
        }
        // candle `minute` has close_time = (minute + 1) * 60.
        let start = Timestamp::new(DateTime::from_timestamp(2 * 60, 0).unwrap());
        let end = Timestamp::new(DateTime::from_timestamp(5 * 60, 0).unwrap());
        let stored = history.range(&symbol, Timeframe::M1, start, end).await;
        // close_time in [120, 300): minutes 1,2,3 (close_time 120,180,240 — minute 4's
        // close_time is exactly 300, excluded by the `< end` half-open bound)
        assert_eq!(stored.len(), 3);
    }

    #[tokio::test]
    async fn range_on_unknown_key_returns_empty() {
        let history = InMemoryCandleHistory::new(100);
        let symbol = Symbol::new("BTCUSDT").unwrap();
        let start = Timestamp::new(DateTime::from_timestamp(0, 0).unwrap());
        let end = Timestamp::new(DateTime::from_timestamp(3600, 0).unwrap());
        let stored = history.range(&symbol, Timeframe::M1, start, end).await;
        assert!(stored.is_empty());
    }
}
