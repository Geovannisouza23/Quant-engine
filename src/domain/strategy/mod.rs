pub mod breakout;
pub mod context;
pub mod ensemble;
pub mod mean_reversion;
pub mod momentum;
pub mod registry;
pub mod result;
#[allow(clippy::module_inception)]
pub mod strategy;
pub mod trend_following;

pub use breakout::BreakoutStrategy;
pub use context::{StrategyContext, StrategyParams};
pub use ensemble::{EnsembleStrategy, WeightedStrategy};
pub use mean_reversion::MeanReversionStrategy;
pub use momentum::MomentumStrategy;
pub use registry::{StrategyMetadata, StrategyRegistry, StrategyRegistryError};
pub use result::StrategyResult;
pub use strategy::{StrategyError, StrategyName, StrategyVersion, TradingStrategy};
pub use trend_following::TrendFollowingStrategy;
