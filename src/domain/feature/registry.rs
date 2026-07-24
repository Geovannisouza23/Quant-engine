use std::collections::HashMap;

use super::feature_schema::FeatureSchemaSet;
use super::feature_version::FeatureVersion;

/// In-memory catalog of `FeatureVersion -> FeatureSchemaSet`. Used by the
/// model-compatibility check (`infrastructure::model::loader`) to verify
/// a model's declared `feature_schema_version` is one the engine
/// actually knows, and by `GetFeatureSchema`. Built once in the
/// composition root, not a global.
pub struct FeatureSchemaRegistry {
    versions: HashMap<String, FeatureSchemaSet>,
    current: FeatureVersion,
}

impl FeatureSchemaRegistry {
    pub fn new(current: FeatureVersion, versions: Vec<FeatureSchemaSet>) -> Self {
        let versions = versions
            .into_iter()
            .map(|set| (set.version.as_str().to_string(), set))
            .collect();
        Self { versions, current }
    }

    pub fn current(&self) -> &FeatureVersion {
        &self.current
    }

    pub fn get(&self, version: &FeatureVersion) -> Option<&FeatureSchemaSet> {
        self.versions.get(version.as_str())
    }

    pub fn current_schema(&self) -> Option<&FeatureSchemaSet> {
        self.get(&self.current)
    }

    pub fn is_known(&self, version: &FeatureVersion) -> bool {
        self.versions.contains_key(version.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_version_is_reported_as_such() {
        let registry = FeatureSchemaRegistry::new(FeatureVersion::new("v1").unwrap(), vec![]);
        assert!(!registry.is_known(&FeatureVersion::new("v99").unwrap()));
    }
}
