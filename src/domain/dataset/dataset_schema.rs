use crate::domain::feature::FeatureVersion;

use super::dataset_version::{DatasetName, DatasetVersion, LabelVersion};

/// Dataset-level versioning, mirroring `FeatureSchema`/`FeatureVersion`'s
/// pattern: a dataset pins a specific feature schema version and label
/// version, so a consumer reading it later knows exactly which
/// definitions produced it.
#[derive(Debug, Clone)]
pub struct DatasetSchema {
    pub name: DatasetName,
    pub version: DatasetVersion,
    pub feature_schema_version: FeatureVersion,
    pub label_version: LabelVersion,
}
