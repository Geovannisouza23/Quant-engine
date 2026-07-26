//! Concrete use cases — implement `application::ports::input` traits,
//! depend only on `domain` and `application::ports::output` (never a
//! concrete `infrastructure` type).

pub mod analyze_market_regime;
pub mod calculate_market_features;
pub mod evaluate_market_signal;
pub mod evaluate_model;
pub mod export_dataset;
pub mod label_pending_decisions;
pub mod register_decision_outcome;
pub mod reload_approved_model;
pub mod run_backtest;
pub mod run_optimization;
pub mod validate_strategy;

pub use analyze_market_regime::AnalyzeMarketRegimeUseCase;
pub use calculate_market_features::CalculateMarketFeaturesUseCase;
pub use evaluate_market_signal::EvaluateMarketSignalUseCase;
pub use evaluate_model::EvaluateModelUseCase;
pub use export_dataset::ExportDatasetUseCase;
pub use label_pending_decisions::{LabelPendingDecisionsUseCase, LabelRunSummary};
pub use register_decision_outcome::RegisterDecisionOutcomeUseCase;
pub use reload_approved_model::ReloadApprovedModelUseCase;
pub use run_backtest::RunBacktestUseCase;
pub use run_optimization::RunOptimizationUseCase;
pub use validate_strategy::ValidateStrategyUseCase;
