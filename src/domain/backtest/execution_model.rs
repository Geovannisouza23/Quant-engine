use thiserror::Error;

use crate::domain::market::Candle;
use crate::domain::shared::Price;
use crate::domain::signal::ActionableSide;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ExecutionModelError {
    #[error("no next candle is available to fill at the next bar's open")]
    NoNextCandle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitTrigger {
    Stop,
    Target,
}

/// How a backtest resolves fill prices. All four implementations operate
/// strictly on the bar the fill occurs on (plus, for
/// [`NextOpenExecution`], the single following bar) — never anything
/// further ahead. That, combined with `domain::backtest::engine`'s use
/// of `CandleSeries::up_to`, is what makes the engine's loop free of
/// look-ahead bias: no execution model here can be handed a candle past
/// the one it is resolving a fill for (or, for `NextOpenExecution`, past
/// the very next one).
pub trait ExecutionModel: Send + Sync {
    /// The fill price for an entry at `side`, given the bar the signal
    /// was generated on (`signal_bar`) and, if available, the bar
    /// immediately after it. Only `NextOpenExecution` uses `next_bar`;
    /// the others fill within `signal_bar` itself.
    fn entry_fill(
        &self,
        side: ActionableSide,
        signal_bar: &Candle,
        next_bar: Option<&Candle>,
    ) -> Result<Price, ExecutionModelError>;

    /// Which of stop/target is realized when a single bar's range
    /// touches both (no intrabar tick data to disambiguate). `bar` is
    /// the bar in question.
    fn resolve_same_bar_touch(&self, side: ActionableSide, bar: &Candle) -> ExitTrigger;
}

/// Assumes a bullish bar's price path was `open -> low -> high -> close`
/// (dipped first, then rallied) and a bearish bar's was
/// `open -> high -> low -> close` — the conventional OHLC-order
/// heuristic. For a long, the stop sits near the low and the target near
/// the high; for a short, the reverse.
fn ohlc_touch_order(side: ActionableSide, bar: &Candle) -> ExitTrigger {
    let bullish = bar.close().value() >= bar.open().value();
    match (side, bullish) {
        // Long: low touched first on a bullish bar -> stop (near low) first.
        (ActionableSide::Buy, true) => ExitTrigger::Stop,
        // Long: high touched first on a bearish bar -> target (near high) first.
        (ActionableSide::Buy, false) => ExitTrigger::Target,
        // Short: low touched first on a bullish bar -> target (near low) first.
        (ActionableSide::Sell, true) => ExitTrigger::Target,
        // Short: high touched first on a bearish bar -> stop (near high) first.
        (ActionableSide::Sell, false) => ExitTrigger::Stop,
    }
}

/// Optimistic baseline: entries and (on same-bar stop/target ambiguity)
/// exits both resolve in the trader's favor.
pub struct ClosePriceExecution;

impl ExecutionModel for ClosePriceExecution {
    fn entry_fill(
        &self,
        _side: ActionableSide,
        signal_bar: &Candle,
        _next_bar: Option<&Candle>,
    ) -> Result<Price, ExecutionModelError> {
        Ok(signal_bar.close())
    }
    fn resolve_same_bar_touch(&self, _side: ActionableSide, _bar: &Candle) -> ExitTrigger {
        ExitTrigger::Target
    }
}

/// Entries fill at the *next* bar's open (the realistic "you can't trade
/// the candle that just told you to trade" model) — fails when there is
/// no next bar (the signal came from the last available candle).
/// Same-bar stop/target ambiguity uses the OHLC-order heuristic.
pub struct NextOpenExecution;

impl ExecutionModel for NextOpenExecution {
    fn entry_fill(
        &self,
        _side: ActionableSide,
        _signal_bar: &Candle,
        next_bar: Option<&Candle>,
    ) -> Result<Price, ExecutionModelError> {
        next_bar
            .map(|c| c.open())
            .ok_or(ExecutionModelError::NoNextCandle)
    }
    fn resolve_same_bar_touch(&self, side: ActionableSide, bar: &Candle) -> ExitTrigger {
        ohlc_touch_order(side, bar)
    }
}

/// Entries fill at the signal bar's close; same-bar stop/target
/// ambiguity is resolved by walking the bar's O-H-L-C path.
pub struct OhlcExecution;

impl ExecutionModel for OhlcExecution {
    fn entry_fill(
        &self,
        _side: ActionableSide,
        signal_bar: &Candle,
        _next_bar: Option<&Candle>,
    ) -> Result<Price, ExecutionModelError> {
        Ok(signal_bar.close())
    }
    fn resolve_same_bar_touch(&self, side: ActionableSide, bar: &Candle) -> ExitTrigger {
        ohlc_touch_order(side, bar)
    }
}

/// Worst-case baseline required by the spec: whenever a bar's range
/// touches both stop and target with no intrabar data to disambiguate,
/// always assume the stop was hit first — the least favorable outcome
/// for the trader, regardless of side. This is a deliberate, documented
/// trade-off (a real conservative fill could still be "wrong" in either
/// direction on any given bar) in exchange for never overstating
/// backtested performance from ambiguous same-bar touches.
pub struct ConservativeExecution;

impl ExecutionModel for ConservativeExecution {
    fn entry_fill(
        &self,
        _side: ActionableSide,
        signal_bar: &Candle,
        _next_bar: Option<&Candle>,
    ) -> Result<Price, ExecutionModelError> {
        Ok(signal_bar.close())
    }
    fn resolve_same_bar_touch(&self, _side: ActionableSide, _bar: &Candle) -> ExitTrigger {
        ExitTrigger::Stop
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;

    use super::*;
    use crate::domain::market::{Symbol, Timeframe};
    use crate::domain::shared::{Quantity, Timestamp};

    fn candle(open: rust_decimal::Decimal, close: rust_decimal::Decimal) -> Candle {
        let open_time = Timestamp::now();
        let close_time = Timestamp::new(open_time.value() + chrono::Duration::minutes(1));
        Candle::new(
            Symbol::new("BTCUSDT").unwrap(),
            Timeframe::M1,
            open_time,
            close_time,
            Price::new(open).unwrap(),
            Price::new(open.max(close) + dec!(1)).unwrap(),
            Price::new(open.min(close) - dec!(1)).unwrap(),
            Price::new(close).unwrap(),
            Quantity::new(dec!(1)).unwrap(),
            true,
        )
        .unwrap()
    }

    #[test]
    fn next_open_requires_a_next_candle() {
        let model = NextOpenExecution;
        let bar = candle(dec!(100), dec!(101));
        assert!(model.entry_fill(ActionableSide::Buy, &bar, None).is_err());
        assert!(
            model
                .entry_fill(ActionableSide::Buy, &bar, Some(&bar))
                .is_ok()
        );
    }

    #[test]
    fn conservative_always_picks_stop() {
        let model = ConservativeExecution;
        let bullish = candle(dec!(100), dec!(105));
        let bearish = candle(dec!(105), dec!(100));
        assert_eq!(
            model.resolve_same_bar_touch(ActionableSide::Buy, &bullish),
            ExitTrigger::Stop
        );
        assert_eq!(
            model.resolve_same_bar_touch(ActionableSide::Sell, &bearish),
            ExitTrigger::Stop
        );
    }

    #[test]
    fn ohlc_heuristic_is_side_aware() {
        let model = OhlcExecution;
        let bullish = candle(dec!(100), dec!(105));
        assert_eq!(
            model.resolve_same_bar_touch(ActionableSide::Buy, &bullish),
            ExitTrigger::Stop
        );
        assert_eq!(
            model.resolve_same_bar_touch(ActionableSide::Sell, &bullish),
            ExitTrigger::Target
        );
    }
}
