use thiserror::Error;

use super::feature_context::FeatureContext;
use super::feature_set::FeatureSet;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum FeatureError {
    #[error("feature pipeline requires at least {minimum} candles, got {found}")]
    InsufficientData { minimum: usize, found: usize },
}

/// The shared seam `OnlineFeaturePipeline` and `HistoricalFeaturePipeline`
/// both implement, guaranteeing the online/historical equivalence
/// property test has one common entry point to call through — both
/// ultimately delegate to `domain::services::feature_calculator`.
pub trait FeaturePipeline {
    fn compute(&self, ctx: &FeatureContext) -> Result<FeatureSet, FeatureError>;
}
