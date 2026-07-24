use crate::domain::shared::Quantity;
use crate::domain::signal::{ActionableSide, StopPrice, TargetPrice};

/// A simulated entry order the backtest engine has decided to submit —
/// exists only inside the closed simulation loop, distinct from any real
/// order type (this crate never constructs a real, exchange-bound
/// order).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SimulatedOrder {
    pub side: ActionableSide,
    pub signal_index: usize,
    pub stop: StopPrice,
    pub target: TargetPrice,
    pub quantity: Quantity,
}
