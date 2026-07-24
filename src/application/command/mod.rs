//! Plain data-only command structs — one per mutating operation. Most
//! are type aliases over the equivalent `application::dto` request
//! shape (the DTO is already transport-agnostic and behavior-free, so a
//! duplicate struct would add nothing); `run_walk_forward` is the one
//! exception, since walk-forward has no dedicated wire request of its
//! own (see that module for why).

pub mod analyze_regime;
pub mod calculate_features;
pub mod evaluate_signal;
pub mod export_dataset;
pub mod register_outcome;
pub mod reload_model;
pub mod run_backtest;
pub mod run_optimization;
pub mod run_walk_forward;
pub mod validate_strategy;

pub use analyze_regime::AnalyzeRegimeCommand;
pub use calculate_features::CalculateFeaturesCommand;
pub use evaluate_signal::EvaluateSignalCommand;
pub use export_dataset::ExportDatasetCommand;
pub use register_outcome::RegisterOutcomeCommand;
pub use reload_model::ReloadModelCommand;
pub use run_backtest::RunBacktestCommand;
pub use run_optimization::RunOptimizationCommand;
pub use run_walk_forward::RunWalkForwardCommand;
pub use validate_strategy::ValidateStrategyCommand;
