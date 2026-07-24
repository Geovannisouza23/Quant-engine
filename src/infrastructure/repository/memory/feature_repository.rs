use std::collections::HashMap;
use std::sync::Mutex;

use async_trait::async_trait;

use crate::application::ports::output::{FeatureRepository, RepositoryError};
use crate::domain::feature::FeatureSet;
use crate::domain::shared::FeatureSetId;

#[derive(Default)]
pub struct InMemoryFeatureRepository {
    sets: Mutex<HashMap<FeatureSetId, FeatureSet>>,
}

impl InMemoryFeatureRepository {
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl FeatureRepository for InMemoryFeatureRepository {
    async fn save(&self, feature_set: &FeatureSet) -> Result<(), RepositoryError> {
        let mut guard = self
            .sets
            .lock()
            .map_err(|_| RepositoryError::OperationFailed("poisoned lock".to_string()))?;
        guard.insert(feature_set.feature_set_id, feature_set.clone());
        Ok(())
    }

    async fn get(&self, id: FeatureSetId) -> Result<Option<FeatureSet>, RepositoryError> {
        let guard = self
            .sets
            .lock()
            .map_err(|_| RepositoryError::OperationFailed("poisoned lock".to_string()))?;
        Ok(guard.get(&id).cloned())
    }
}
