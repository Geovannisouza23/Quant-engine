//! Wires pure `domain` types that need explicit construction (as
//! opposed to `infrastructure` adapters — see `providers.rs`): the
//! regime detector, the strategy registry, and the feature schema
//! registry. Nothing here touches `std::env`, I/O, or a clock.

use std::sync::Arc;

use thiserror::Error;

use crate::config::Settings;
use crate::domain::feature::{FeatureSchemaRegistry, FeatureSchemaSet, FeatureVersion};
use crate::domain::services::{
    AtrStop, DefaultRegimeDetector, RegimeDetector, RegimeThresholds, RiskRewardTarget,
};
use crate::domain::shared::DomainError;
use crate::domain::strategy::breakout::BreakoutStrategy;
use crate::domain::strategy::mean_reversion::MeanReversionStrategy;
use crate::domain::strategy::momentum::MomentumStrategy;
use crate::domain::strategy::trend_following::TrendFollowingStrategy;
use crate::domain::strategy::{StrategyRegistry, StrategyRegistryError, TradingStrategy};

#[derive(Debug, Error)]
pub enum ModuleError {
    #[error(transparent)]
    Domain(#[from] DomainError),
    #[error(transparent)]
    StrategyRegistry(#[from] StrategyRegistryError),
}

pub fn build_regime_detector() -> Arc<dyn RegimeDetector> {
    Arc::new(DefaultRegimeDetector::new(
        RegimeThresholds::default(),
        "v1",
    ))
}

pub fn build_feature_schema_registry(
    settings: &Settings,
) -> Result<Arc<FeatureSchemaRegistry>, ModuleError> {
    let version = FeatureVersion::new(&settings.feature.schema_version)?;
    Ok(Arc::new(FeatureSchemaRegistry::new(
        version.clone(),
        vec![FeatureSchemaSet::v1(version)],
    )))
}

/// The stop/target combination every built-in strategy is wired with —
/// a plain ATR-based stop and a fixed 2:1 risk:reward target. Strategy
/// parameter *overrides* (per-request or per-optimization-candidate)
/// still flow through `StrategyParams`/`context.params`; this only fixes
/// which stop/target *calculators* each strategy uses, not their inputs.
fn default_stop() -> Box<dyn crate::domain::services::StopCalculator> {
    Box::new(AtrStop {
        period: 14,
        multiplier: rust_decimal_macros::dec!(2),
    })
}

fn default_target() -> Box<dyn crate::domain::services::TargetCalculator> {
    Box::new(RiskRewardTarget {
        ratio: rust_decimal_macros::dec!(2),
    })
}

/// Builds and registers every strategy named in
/// `settings.strategy.enabled_strategies` that this crate actually
/// implements. `"ensemble"` is a documented pseudo-entry in that list
/// (it advertises that ensemble evaluation is available, not a
/// registrable strategy of its own — `EvaluateMarketSignalUseCase`
/// synthesizes an `EnsembleStrategy` on demand when a caller requests
/// more than one strategy by name) and is silently skipped here, as is
/// any other unrecognized name.
pub fn build_strategy_registry(settings: &Settings) -> Result<Arc<StrategyRegistry>, ModuleError> {
    let mut registry = StrategyRegistry::new();
    for name in &settings.strategy.enabled_strategies {
        let strategy: Option<Arc<dyn TradingStrategy>> = match name.as_str() {
            "momentum" => Some(Arc::new(MomentumStrategy::new(
                default_stop(),
                default_target(),
            ))),
            "breakout" => Some(Arc::new(BreakoutStrategy::new(
                default_stop(),
                default_target(),
            ))),
            "trend_following" => Some(Arc::new(TrendFollowingStrategy::new(
                default_stop(),
                default_target(),
            ))),
            "mean_reversion" => Some(Arc::new(MeanReversionStrategy::new(
                default_stop(),
                default_target(),
            ))),
            _ => None,
        };
        if let Some(strategy) = strategy {
            registry.register(strategy)?;
        }
    }
    Ok(Arc::new(registry))
}
