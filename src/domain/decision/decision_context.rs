use crate::domain::event::NewsContext;
use crate::domain::feature::FeatureSet;
use crate::domain::market::MarketRegime;

/// Everything a `QuantitativeDecision` was made from, persisted verbatim
/// so a later `TrainingRecord` join has the exact inputs, not a
/// re-derivation of them.
#[derive(Debug, Clone)]
pub struct DecisionContext {
    pub feature_set: FeatureSet,
    pub news: Option<NewsContext>,
    pub regime: MarketRegime,
}
