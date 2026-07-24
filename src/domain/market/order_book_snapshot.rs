use rust_decimal::Decimal;

use super::symbol::Symbol;
use crate::domain::shared::{Price, Quantity, Timestamp, checked_div};

#[derive(Debug, Clone, PartialEq)]
pub struct OrderBookLevel {
    pub price: Price,
    pub quantity: Quantity,
}

/// A top-of-book snapshot. Feeds the `order_book_imbalance` feature and
/// the spread-in-bps feature.
#[derive(Debug, Clone, PartialEq)]
pub struct OrderBookSnapshot {
    symbol: Symbol,
    timestamp: Timestamp,
    bids: Vec<OrderBookLevel>,
    asks: Vec<OrderBookLevel>,
}

impl OrderBookSnapshot {
    pub fn new(
        symbol: Symbol,
        timestamp: Timestamp,
        bids: Vec<OrderBookLevel>,
        asks: Vec<OrderBookLevel>,
    ) -> Self {
        Self {
            symbol,
            timestamp,
            bids,
            asks,
        }
    }

    pub fn symbol(&self) -> &Symbol {
        &self.symbol
    }
    pub fn timestamp(&self) -> Timestamp {
        self.timestamp
    }
    pub fn bids(&self) -> &[OrderBookLevel] {
        &self.bids
    }
    pub fn asks(&self) -> &[OrderBookLevel] {
        &self.asks
    }

    pub fn best_bid(&self) -> Option<&OrderBookLevel> {
        self.bids.iter().max_by_key(|level| level.price.value())
    }

    pub fn best_ask(&self) -> Option<&OrderBookLevel> {
        self.asks.iter().min_by_key(|level| level.price.value())
    }

    /// Spread in basis points: `(ask - bid) / mid * 10_000`. `None` when
    /// either side of the book is empty or the midpoint is zero.
    pub fn spread_bps(&self) -> Option<Decimal> {
        let bid = self.best_bid()?.price.value();
        let ask = self.best_ask()?.price.value();
        let mid = checked_div(bid + ask, Decimal::TWO)?;
        checked_div(ask - bid, mid).map(|ratio| ratio * Decimal::from(10_000))
    }

    /// `(bid_depth - ask_depth) / (bid_depth + ask_depth)`, in `[-1, 1]`.
    /// Positive means more resting buy pressure. `None` when both sides
    /// are empty.
    pub fn imbalance(&self) -> Option<Decimal> {
        let bid_depth: Decimal = self.bids.iter().map(|l| l.quantity.value()).sum();
        let ask_depth: Decimal = self.asks.iter().map(|l| l.quantity.value()).sum();
        checked_div(bid_depth - ask_depth, bid_depth + ask_depth)
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;

    use super::*;

    fn level(price: Decimal, qty: Decimal) -> OrderBookLevel {
        OrderBookLevel {
            price: Price::new(price).unwrap(),
            quantity: Quantity::new(qty).unwrap(),
        }
    }

    #[test]
    fn imbalance_is_zero_for_balanced_book() {
        let snapshot = OrderBookSnapshot::new(
            Symbol::new("BTCUSDT").unwrap(),
            Timestamp::now(),
            vec![level(dec!(100), dec!(5))],
            vec![level(dec!(101), dec!(5))],
        );
        assert_eq!(snapshot.imbalance(), Some(Decimal::ZERO));
    }

    #[test]
    fn imbalance_none_when_both_sides_empty() {
        let snapshot = OrderBookSnapshot::new(
            Symbol::new("BTCUSDT").unwrap(),
            Timestamp::now(),
            vec![],
            vec![],
        );
        assert_eq!(snapshot.imbalance(), None);
    }

    #[test]
    fn spread_bps_positive_for_normal_book() {
        let snapshot = OrderBookSnapshot::new(
            Symbol::new("BTCUSDT").unwrap(),
            Timestamp::now(),
            vec![level(dec!(100), dec!(5))],
            vec![level(dec!(101), dec!(5))],
        );
        assert!(snapshot.spread_bps().unwrap() > Decimal::ZERO);
    }
}
