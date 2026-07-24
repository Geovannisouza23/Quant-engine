use rust_decimal::Decimal;

use super::symbol::Symbol;
use super::timeframe::Timeframe;
use crate::domain::shared::{DomainError, Price, Quantity, Timestamp};

/// A single OHLCV candle. Construction validates the OHLC invariants
/// (points 8–12 of the market-data validation checklist) so an
/// `Candle` value is always internally consistent — the remaining
/// checklist points (duplicates, gaps, ordering, staleness, ...) are
/// series-level concerns handled by `CandleSeries`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candle {
    symbol: Symbol,
    timeframe: Timeframe,
    open_time: Timestamp,
    close_time: Timestamp,
    open: Price,
    high: Price,
    low: Price,
    close: Price,
    volume: Quantity,
    closed: bool,
}

impl Candle {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        symbol: Symbol,
        timeframe: Timeframe,
        open_time: Timestamp,
        close_time: Timestamp,
        open: Price,
        high: Price,
        low: Price,
        close: Price,
        volume: Quantity,
        closed: bool,
    ) -> Result<Self, DomainError> {
        if high.value() < low.value() {
            return Err(DomainError::InvalidPrice {
                value: format!("high {high} < low {low}"),
            });
        }
        if high.value() < open.value() {
            return Err(DomainError::InvalidPrice {
                value: format!("high {high} < open {open}"),
            });
        }
        if high.value() < close.value() {
            return Err(DomainError::InvalidPrice {
                value: format!("high {high} < close {close}"),
            });
        }
        if low.value() > open.value() {
            return Err(DomainError::InvalidPrice {
                value: format!("low {low} > open {open}"),
            });
        }
        if low.value() > close.value() {
            return Err(DomainError::InvalidPrice {
                value: format!("low {low} > close {close}"),
            });
        }
        if open_time.value() >= close_time.value() {
            return Err(DomainError::NonFinite {
                value: "open_time must precede close_time".to_string(),
            });
        }
        Ok(Self {
            symbol,
            timeframe,
            open_time,
            close_time,
            open,
            high,
            low,
            close,
            volume,
            closed,
        })
    }

    pub fn symbol(&self) -> &Symbol {
        &self.symbol
    }
    pub fn timeframe(&self) -> Timeframe {
        self.timeframe
    }
    pub fn open_time(&self) -> Timestamp {
        self.open_time
    }
    pub fn close_time(&self) -> Timestamp {
        self.close_time
    }
    pub fn open(&self) -> Price {
        self.open
    }
    pub fn high(&self) -> Price {
        self.high
    }
    pub fn low(&self) -> Price {
        self.low
    }
    pub fn close(&self) -> Price {
        self.close
    }
    pub fn volume(&self) -> Quantity {
        self.volume
    }
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// `high - low`, the candle's own true range component (excludes the
    /// prior-close gap term — `domain::indicator::atr::true_range`
    /// combines this with the previous candle for the full definition).
    pub fn range(&self) -> Decimal {
        self.high.value() - self.low.value()
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;

    use super::*;

    fn ts(minute: i64) -> Timestamp {
        Timestamp::new(chrono::DateTime::from_timestamp(minute * 60, 0).unwrap())
    }

    fn valid_candle() -> Candle {
        Candle::new(
            Symbol::new("BTCUSDT").unwrap(),
            Timeframe::M1,
            ts(0),
            ts(1),
            Price::new(dec!(100)).unwrap(),
            Price::new(dec!(110)).unwrap(),
            Price::new(dec!(95)).unwrap(),
            Price::new(dec!(105)).unwrap(),
            Quantity::new(dec!(10)).unwrap(),
            true,
        )
        .unwrap()
    }

    #[test]
    fn accepts_well_formed_candle() {
        let candle = valid_candle();
        assert_eq!(candle.range(), dec!(15));
    }

    #[test]
    fn rejects_high_below_low() {
        let result = Candle::new(
            Symbol::new("BTCUSDT").unwrap(),
            Timeframe::M1,
            ts(0),
            ts(1),
            Price::new(dec!(100)).unwrap(),
            Price::new(dec!(90)).unwrap(), // high < low
            Price::new(dec!(95)).unwrap(),
            Price::new(dec!(92)).unwrap(),
            Quantity::new(dec!(1)).unwrap(),
            true,
        );
        assert!(result.is_err());
    }

    #[test]
    fn rejects_open_after_close_time() {
        let result = Candle::new(
            Symbol::new("BTCUSDT").unwrap(),
            Timeframe::M1,
            ts(1),
            ts(0),
            Price::new(dec!(100)).unwrap(),
            Price::new(dec!(110)).unwrap(),
            Price::new(dec!(95)).unwrap(),
            Price::new(dec!(105)).unwrap(),
            Quantity::new(dec!(1)).unwrap(),
            true,
        );
        assert!(result.is_err());
    }

    #[test]
    fn rejects_close_above_high() {
        let result = Candle::new(
            Symbol::new("BTCUSDT").unwrap(),
            Timeframe::M1,
            ts(0),
            ts(1),
            Price::new(dec!(100)).unwrap(),
            Price::new(dec!(105)).unwrap(),
            Price::new(dec!(95)).unwrap(),
            Price::new(dec!(200)).unwrap(), // close > high
            Quantity::new(dec!(1)).unwrap(),
            true,
        );
        assert!(result.is_err());
    }
}
