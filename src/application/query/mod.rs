//! Read-only query handlers, called directly by `interfaces` (queries
//! don't need the same swap-a-port flexibility mutating commands do, so
//! they aren't behind a formal `ports::input` trait).

pub mod get_backtest_result;
pub mod get_feature_schema;
pub mod get_model_metadata;
pub mod get_optimization_result;
pub mod get_strategy_metadata;
pub mod health;

pub use get_backtest_result::GetBacktestResultQuery;
pub use get_feature_schema::GetFeatureSchemaQuery;
pub use get_model_metadata::GetModelMetadataQuery;
pub use get_optimization_result::GetOptimizationResultQuery;
pub use get_strategy_metadata::{GetStrategyMetadataQuery, StrategyMetadataDto};
pub use health::{HealthQuery, ReadinessReport};
