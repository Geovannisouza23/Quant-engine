pub mod adx;
pub mod atr;
pub mod bollinger;
pub mod ema;
// `indicator.rs` inside `indicator/` is the tree layout the project spec
// requires (it holds the shared `Indicator` trait + `IndicatorError`,
// named after the module rather than after a specific calculation like
// its siblings) — same pattern repeats for `domain::strategy::strategy`.
#[allow(clippy::module_inception)]
pub mod indicator;
pub mod macd;
pub mod momentum;
pub mod registry;
pub mod rsi;
pub mod sma;
pub mod volume;
pub mod vwap;

pub use adx::Adx;
pub use atr::{Atr, true_range};
pub use bollinger::{Bollinger, BollingerBands, HighestHigh, LowestLow, StdDev};
pub use ema::Ema;
pub use indicator::{Indicator, IndicatorError};
pub use macd::{Macd, MacdOutput};
pub use momentum::{Momentum, RateOfChange};
pub use rsi::Rsi;
pub use sma::Sma;
pub use volume::{VolumeMovingAverage, average_volume, volume_ratio};
pub use vwap::{Vwap, distance_from_last};
