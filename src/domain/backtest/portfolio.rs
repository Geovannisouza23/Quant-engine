use rust_decimal::Decimal;

use crate::domain::shared::{Price, Timestamp, checked_div};
use crate::domain::signal::ActionableSide;

use super::configuration::{FeeRate, InitialCapital, Slippage};
use super::simulated_position::SimulatedPosition;
use super::trade::{ExitReason, Trade};

/// The backtest engine's self-contained simulated broker/ledger. Exists
/// only for the duration of one `BacktestEngine::run` call — never
/// touches a real account, balance, or exchange.
pub struct Portfolio {
    cash: Decimal,
    open_position: Option<SimulatedPosition>,
    trades: Vec<Trade>,
    equity_curve: Vec<(Timestamp, Decimal)>,
}

impl Portfolio {
    pub fn new(initial_capital: InitialCapital) -> Self {
        Self {
            cash: initial_capital.value().value(),
            open_position: None,
            trades: Vec::new(),
            equity_curve: Vec::new(),
        }
    }

    pub fn open_position(&self) -> Option<&SimulatedPosition> {
        self.open_position.as_ref()
    }

    pub fn open_position_mut(&mut self) -> Option<&mut SimulatedPosition> {
        self.open_position.as_mut()
    }

    pub fn trades(&self) -> &[Trade] {
        &self.trades
    }

    pub fn equity_curve(&self) -> &[(Timestamp, Decimal)] {
        &self.equity_curve
    }

    /// Sizes a position from a fraction of *current* equity risked
    /// (distance from entry to stop), never exceeding what `cash` can
    /// actually cover at the fill price. `None` when the risk distance
    /// is zero (a degenerate stop placed at the entry price) or `cash`
    /// is exhausted.
    pub fn size_position(
        &self,
        entry: Price,
        stop: Price,
        risk_fraction: Decimal,
    ) -> Option<Decimal> {
        let risk_distance = (entry.value() - stop.value()).abs();
        if risk_distance.is_zero() {
            return None;
        }
        let risk_amount = self.cash * risk_fraction;
        let risk_sized_quantity = checked_div(risk_amount, risk_distance)?;
        let max_affordable_quantity = checked_div(self.cash, entry.value())?;
        let quantity = risk_sized_quantity.min(max_affordable_quantity);
        if quantity <= Decimal::ZERO {
            None
        } else {
            Some(quantity)
        }
    }

    pub fn open(&mut self, position: SimulatedPosition, entry_fee: Decimal) {
        self.cash -= entry_fee;
        self.open_position = Some(position);
    }

    /// Closes the open position at `exit_price`, realizing P&L net of
    /// `fee_rate` and `slippage` (both strictly reduce `pnl` — never
    /// improve it, by construction of the arithmetic below).
    pub fn close(
        &mut self,
        exit_price: Price,
        exit_time: Timestamp,
        exit_reason: ExitReason,
        fee_rate: FeeRate,
        slippage_rate: Slippage,
    ) -> Option<Trade> {
        let position = self.open_position.take()?;
        let notional = exit_price.value() * position.quantity.value();
        let fees = notional * fee_rate.value().value();
        let slippage = notional * slippage_rate.value().value();

        let gross_pnl = match position.side {
            ActionableSide::Buy => {
                (exit_price.value() - position.entry_price.value()) * position.quantity.value()
            }
            ActionableSide::Sell => {
                (position.entry_price.value() - exit_price.value()) * position.quantity.value()
            }
        };
        let pnl = gross_pnl - fees - slippage;

        self.cash += pnl;
        let trade = Trade {
            side: position.side,
            entry_price: position.entry_price,
            exit_price,
            quantity: position.quantity,
            entered_at: position.entry_time,
            exited_at: exit_time,
            pnl,
            fees,
            slippage,
            exit_reason,
            mfe: position.mfe,
            mae: position.mae,
        };
        self.trades.push(trade);
        Some(trade)
    }

    pub fn mark_to_market(&self, current_price: Price) -> Decimal {
        match &self.open_position {
            Some(position) => self.cash + position.unrealized_pnl(current_price),
            None => self.cash,
        }
    }

    pub fn record_equity(&mut self, at: Timestamp, current_price: Price) {
        let equity = self.mark_to_market(current_price);
        self.equity_curve.push((at, equity));
    }

    pub fn final_equity(&self) -> Decimal {
        self.equity_curve
            .last()
            .map(|(_, equity)| *equity)
            .unwrap_or(self.cash)
    }
}
