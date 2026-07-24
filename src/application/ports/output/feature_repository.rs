use async_trait::async_trait;

use crate::domain::feature::FeatureSet;
use crate::domain::shared::FeatureSetId;

use super::RepositoryError;

/// Lookup storage for individual `FeatureSet`s (e.g. resolving the
/// `feature_set_id` a `TrainingRecord` references back to its full
/// feature values). Bulk historical output goes through `DatasetSink`
/// directly to Parquet, not through this repository — this port is for
/// point lookups, not batch scans.
#[async_trait]
pub trait FeatureRepository: Send + Sync {
    async fn save(&self, feature_set: &FeatureSet) -> Result<(), RepositoryError>;
    async fn get(&self, id: FeatureSetId) -> Result<Option<FeatureSet>, RepositoryError>;
}
