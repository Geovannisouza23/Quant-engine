//! Input ports: one trait per use case, implemented by
//! `application::usecase::*` and called by `interfaces::grpc::service`
//! (and, for the async job flows, `interfaces::consumer::*`). Filled in
//! alongside `application::usecase`.

pub mod analyze_regime;
pub mod calculate_features;
pub mod evaluate_model;
pub mod evaluate_signal;
pub mod export_dataset;
pub mod register_outcome;
pub mod reload_model;
pub mod run_backtest;
pub mod run_optimization;
pub mod validate_strategy;

pub use analyze_regime::AnalyzeRegimePort;
pub use calculate_features::CalculateFeaturesPort;
pub use evaluate_model::EvaluateModelPort;
pub use evaluate_signal::EvaluateSignalPort;
pub use export_dataset::ExportDatasetPort;
pub use register_outcome::RegisterOutcomePort;
pub use reload_model::ReloadModelPort;
pub use run_backtest::RunBacktestPort;
pub use run_optimization::RunOptimizationPort;
pub use validate_strategy::ValidateStrategyPort;
