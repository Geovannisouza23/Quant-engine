pub mod configuration;
#[allow(clippy::module_inception)]
pub mod engine;
pub mod execution_model;
pub mod metrics;
pub mod portfolio;
pub mod result;
pub mod simulated_order;
pub mod simulated_position;
pub mod trade;

pub use configuration::{BacktestConfiguration, FeeRate, InitialCapital, Slippage};
pub use engine::{
    BacktestEngine, BacktestError, CancellationSignal, NeverCancelled, NoopProgress,
    ProgressReporter,
};
pub use execution_model::{
    ClosePriceExecution, ConservativeExecution, ExecutionModel, ExecutionModelError, ExitTrigger,
    NextOpenExecution, OhlcExecution,
};
pub use metrics::{BacktestMetrics, MetricValue};
pub use portfolio::Portfolio;
pub use result::BacktestResult;
pub use simulated_order::SimulatedOrder;
pub use simulated_position::SimulatedPosition;
pub use trade::{ExitReason, Trade};
