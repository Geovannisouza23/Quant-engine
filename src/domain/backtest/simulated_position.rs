use rust_decimal::Decimal;

use crate::domain::market::Candle;
use crate::domain::shared::{Price, Quantity, Timestamp};
use crate::domain::signal::{ActionableSide, StopPrice, TargetPrice};

/// A currently-open simulated position. `mfe`/`mae` (maximum favorable /
/// adverse excursion, in price units) are updated bar-by-bar via
/// `update_excursion` as the position lives, using only the bar it is
/// called with — never future data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SimulatedPosition {
    pub side: ActionableSide,
    pub entry_price: Price,
    pub entry_time: Timestamp,
    pub entry_index: usize,
    pub stop: StopPrice,
    pub target: TargetPrice,
    pub quantity: Quantity,
    pub mfe: Decimal,
    pub mae: Decimal,
}

impl SimulatedPosition {
    pub fn new(
        side: ActionableSide,
        entry_price: Price,
        entry_time: Timestamp,
        entry_index: usize,
        stop: StopPrice,
        target: TargetPrice,
        quantity: Quantity,
    ) -> Self {
        Self {
            side,
            entry_price,
            entry_time,
            entry_index,
            stop,
            target,
            quantity,
            mfe: Decimal::ZERO,
            mae: Decimal::ZERO,
        }
    }

    pub fn update_excursion(&mut self, bar: &Candle) {
        let (favorable_extreme, adverse_extreme) = match self.side {
            ActionableSide::Buy => (bar.high().value(), bar.low().value()),
            ActionableSide::Sell => (bar.low().value(), bar.high().value()),
        };
        let entry = self.entry_price.value();
        let favorable_excursion = match self.side {
            ActionableSide::Buy => favorable_extreme - entry,
            ActionableSide::Sell => entry - favorable_extreme,
        };
        let adverse_excursion = match self.side {
            ActionableSide::Buy => entry - adverse_extreme,
            ActionableSide::Sell => adverse_extreme - entry,
        };
        self.mfe = self.mfe.max(favorable_excursion);
        self.mae = self.mae.max(adverse_excursion);
    }

    /// Whether `bar`'s range touches the stop / the target, respectively.
    pub fn touches(&self, bar: &Candle) -> (bool, bool) {
        let (low, high) = (bar.low().value(), bar.high().value());
        let stop = self.stop.value().value();
        let target = self.target.value().value();
        match self.side {
            ActionableSide::Buy => (low <= stop, high >= target),
            ActionableSide::Sell => (high >= stop, low <= target),
        }
    }

    pub fn unrealized_pnl(&self, current_price: Price) -> Decimal {
        let diff = match self.side {
            ActionableSide::Buy => current_price.value() - self.entry_price.value(),
            ActionableSide::Sell => self.entry_price.value() - current_price.value(),
        };
        diff * self.quantity.value()
    }
}
