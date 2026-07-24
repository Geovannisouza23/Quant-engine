use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::application::ports::output::{ModelRegistry, ModelRegistryError};
use crate::domain::feature::FeatureVersion;
use crate::domain::prediction::{ModelMetadata, ModelName, ModelStage, ModelVersion};
use crate::infrastructure::storage::safe_join;

/// Mirrors `metadata.json` exactly — deliberately a *private*,
/// infra-local struct, never deserialized straight into
/// `domain::prediction::ModelMetadata` (which has no `serde` derive and
/// intentionally different field shape/names): each layer maps at its
/// own boundary.
#[derive(Debug, Deserialize)]
struct ManifestFile {
    model_name: String,
    version: String,
    state: String,
    feature_schema_version: String,
    artifact_filename: String,
    artifact_sha256: String,
    #[serde(default)]
    retired: bool,
}

fn stage_matches(state: &str, stage: ModelStage) -> bool {
    state.eq_ignore_ascii_case(stage.as_str())
}

/// The MVP `ModelRegistry`: `{root}/{model_name}/{version}/metadata.json`
/// (+ `model.onnx` alongside it, referenced by `artifact_filename`). Real
/// (not a fake) — hash verification and warm-up live in
/// `infrastructure::model::loader`, which is what makes this adapter
/// swappable for a real remote Model Registry service later without
/// touching the loader or any `ModelInference` provider: only this file
/// changes.
pub struct LocalFilesystemModelRegistry {
    root: PathBuf,
}

impl LocalFilesystemModelRegistry {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn model_dir(&self, model_name: &str) -> Result<PathBuf, ModelRegistryError> {
        safe_join(&self.root, Path::new(model_name))
            .map_err(|err| ModelRegistryError::Backend(err.to_string()))
    }

    fn read_manifest(path: &Path) -> Option<ManifestFile> {
        let bytes = fs::read(path).ok()?;
        serde_json::from_slice(&bytes).ok()
    }

    fn to_domain(manifest: &ManifestFile) -> Result<ModelMetadata, ModelRegistryError> {
        Ok(ModelMetadata {
            name: ModelName::new(&manifest.model_name)
                .map_err(|e| ModelRegistryError::Backend(e.to_string()))?,
            version: ModelVersion::new(&manifest.version)
                .map_err(|e| ModelRegistryError::Backend(e.to_string()))?,
            stage: match manifest.state.to_ascii_uppercase().as_str() {
                "CANARY" => ModelStage::Canary,
                "PRODUCTION" => ModelStage::Production,
                _ => ModelStage::Approved,
            },
            feature_schema_version: FeatureVersion::new(&manifest.feature_schema_version)
                .map_err(|e| ModelRegistryError::Backend(e.to_string()))?,
            artifact_sha256: manifest.artifact_sha256.clone(),
            retired: manifest.retired,
        })
    }

    fn all_manifests(
        &self,
        model_name: &str,
    ) -> Result<Vec<(PathBuf, ManifestFile)>, ModelRegistryError> {
        let model_dir = self.model_dir(model_name)?;
        let Ok(entries) = fs::read_dir(&model_dir) else {
            return Ok(Vec::new());
        };
        let mut found = Vec::new();
        for entry in entries.flatten() {
            let version_dir = entry.path();
            if !version_dir.is_dir() {
                continue;
            }
            let manifest_path = version_dir.join("metadata.json");
            if let Some(manifest) = Self::read_manifest(&manifest_path) {
                found.push((version_dir, manifest));
            }
        }
        Ok(found)
    }
}

impl ModelRegistry for LocalFilesystemModelRegistry {
    fn find_active(
        &self,
        model_name: &str,
        stage: ModelStage,
    ) -> Result<ModelMetadata, ModelRegistryError> {
        let candidates = self.all_manifests(model_name)?;
        let mut matching: Vec<ManifestFile> = candidates
            .into_iter()
            .map(|(_, m)| m)
            .filter(|m| !m.retired && stage_matches(&m.state, stage))
            .collect();
        // Deterministic tie-break: highest version string, lexicographically.
        matching.sort_by(|a, b| a.version.cmp(&b.version));
        let Some(manifest) = matching.pop() else {
            return Err(ModelRegistryError::NoActiveModel {
                name: model_name.to_string(),
                stage,
            });
        };
        Self::to_domain(&manifest)
    }

    fn read_artifact(&self, metadata: &ModelMetadata) -> Result<Vec<u8>, ModelRegistryError> {
        let candidates = self.all_manifests(metadata.name.as_str())?;
        let Some((version_dir, manifest)) = candidates
            .into_iter()
            .find(|(_, m)| m.version == metadata.version.as_str())
        else {
            return Err(ModelRegistryError::VersionNotFound {
                name: metadata.name.to_string(),
                version: metadata.version.to_string(),
            });
        };
        let artifact_path = safe_join(&version_dir, Path::new(&manifest.artifact_filename))
            .map_err(|err| ModelRegistryError::Backend(err.to_string()))?;
        fs::read(&artifact_path).map_err(|err| ModelRegistryError::Backend(err.to_string()))
    }

    fn list_versions(&self, model_name: &str) -> Result<Vec<ModelMetadata>, ModelRegistryError> {
        self.all_manifests(model_name)?
            .iter()
            .map(|(_, m)| Self::to_domain(m))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_manifest(root: &Path, model_name: &str, version: &str, state: &str, retired: bool) {
        let dir = root.join(model_name).join(version);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("model.onnx"), b"fake-model-bytes").unwrap();
        let manifest = serde_json::json!({
            "model_name": model_name,
            "version": version,
            "state": state,
            "feature_schema_version": "v1",
            "artifact_filename": "model.onnx",
            "artifact_sha256": "deadbeef",
            "retired": retired,
        });
        fs::write(
            dir.join("metadata.json"),
            serde_json::to_vec(&manifest).unwrap(),
        )
        .unwrap();
    }

    #[test]
    fn finds_the_active_approved_model() {
        let dir = tempfile::tempdir().unwrap();
        write_manifest(dir.path(), "signal-quality", "1.0.0", "APPROVED", false);
        let registry = LocalFilesystemModelRegistry::new(dir.path());
        let metadata = registry
            .find_active("signal-quality", ModelStage::Approved)
            .unwrap();
        assert_eq!(metadata.version.as_str(), "1.0.0");
    }

    #[test]
    fn retired_models_are_never_returned() {
        let dir = tempfile::tempdir().unwrap();
        write_manifest(dir.path(), "signal-quality", "1.0.0", "APPROVED", true);
        let registry = LocalFilesystemModelRegistry::new(dir.path());
        assert!(
            registry
                .find_active("signal-quality", ModelStage::Approved)
                .is_err()
        );
    }

    #[test]
    fn picks_the_highest_version_when_several_are_active() {
        let dir = tempfile::tempdir().unwrap();
        write_manifest(dir.path(), "signal-quality", "1.0.0", "APPROVED", false);
        write_manifest(dir.path(), "signal-quality", "2.0.0", "APPROVED", false);
        let registry = LocalFilesystemModelRegistry::new(dir.path());
        let metadata = registry
            .find_active("signal-quality", ModelStage::Approved)
            .unwrap();
        assert_eq!(metadata.version.as_str(), "2.0.0");
    }

    #[test]
    fn reads_the_artifact_bytes() {
        let dir = tempfile::tempdir().unwrap();
        write_manifest(dir.path(), "signal-quality", "1.0.0", "APPROVED", false);
        let registry = LocalFilesystemModelRegistry::new(dir.path());
        let metadata = registry
            .find_active("signal-quality", ModelStage::Approved)
            .unwrap();
        let bytes = registry.read_artifact(&metadata).unwrap();
        assert_eq!(bytes, b"fake-model-bytes");
    }
}
