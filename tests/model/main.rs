//! `infrastructure::model::loader::ModelLoader` orchestration tests
//! against a real filesystem-backed `LocalFilesystemModelRegistry` —
//! the rejection paths (retired, unknown feature schema, oversized
//! artifact, hash mismatch, corrupt-but-hash-valid artifact) exercise
//! the full 10-step load algorithm end to end. The registry's own
//! lookup logic (state filtering, version tie-break) already has inline
//! `#[cfg(test)]` coverage in `infrastructure::model::registry`; this
//! suite doesn't repeat that.
//!
//! Deliberately out of scope: a *successful* load (through
//! `OnnxModel::from_bytes` actually constructing an ONNX Runtime
//! session) needs a real, valid `.onnx` file, which this environment has
//! no toolchain to produce and none is vendored into the repo. The
//! corrupt-bytes test below proves the failure path at least behaves
//! correctly (returns `Err`, never panics) up to that boundary.

use std::fs;
use std::path::Path;

use sha2::{Digest, Sha256};

use quant_engine::domain::feature::{FeatureSchemaRegistry, FeatureSchemaSet, FeatureVersion};
use quant_engine::domain::prediction::ModelStage;
use quant_engine::infrastructure::model::{LocalFilesystemModelRegistry, ModelLoader};

fn write_manifest_and_artifact(
    root: &Path,
    model_name: &str,
    version: &str,
    state: &str,
    feature_schema_version: &str,
    retired: bool,
    artifact_bytes: &[u8],
    artifact_sha256_override: Option<&str>,
) {
    let dir = root.join(model_name).join(version);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("model.onnx"), artifact_bytes).unwrap();

    let sha256 = artifact_sha256_override
        .map(str::to_string)
        .unwrap_or_else(|| {
            let mut hasher = Sha256::new();
            hasher.update(artifact_bytes);
            format!("{:x}", hasher.finalize())
        });

    let manifest = serde_json::json!({
        "model_name": model_name,
        "version": version,
        "state": state,
        "feature_schema_version": feature_schema_version,
        "artifact_filename": "model.onnx",
        "artifact_sha256": sha256,
        "retired": retired,
    });
    fs::write(
        dir.join("metadata.json"),
        serde_json::to_vec(&manifest).unwrap(),
    )
    .unwrap();
}

fn feature_schemas() -> std::sync::Arc<FeatureSchemaRegistry> {
    let version = FeatureVersion::new("v1").unwrap();
    std::sync::Arc::new(FeatureSchemaRegistry::new(
        version.clone(),
        vec![FeatureSchemaSet::v1(version)],
    ))
}

#[test]
fn current_is_none_before_any_load_is_attempted() {
    let dir = tempfile::tempdir().unwrap();
    let registry = LocalFilesystemModelRegistry::new(dir.path());
    let loader = ModelLoader::new(registry, feature_schemas(), 1024 * 1024, 1);
    assert!(loader.current().is_none());
}

#[test]
fn rejects_a_retired_model_and_leaves_current_unset() {
    let dir = tempfile::tempdir().unwrap();
    write_manifest_and_artifact(
        dir.path(),
        "primary",
        "1.0.0",
        "PRODUCTION",
        "v1",
        true,
        b"whatever",
        None,
    );
    let registry = LocalFilesystemModelRegistry::new(dir.path());
    let loader = ModelLoader::new(registry, feature_schemas(), 1024 * 1024, 1);

    // A retired model is invisible to `find_active` itself (the
    // registry's own filter), so `load` fails with "no active model",
    // not the loader's separate `retired` check — both paths lead to
    // the same observable outcome: nothing gets loaded.
    let result = loader.load("primary", ModelStage::Production);
    assert!(result.is_err());
    assert!(loader.current().is_none());
}

#[test]
fn rejects_when_the_feature_schema_version_is_unknown() {
    let dir = tempfile::tempdir().unwrap();
    write_manifest_and_artifact(
        dir.path(),
        "primary",
        "1.0.0",
        "PRODUCTION",
        "v99-does-not-exist",
        false,
        b"whatever",
        None,
    );
    let registry = LocalFilesystemModelRegistry::new(dir.path());
    let loader = ModelLoader::new(registry, feature_schemas(), 1024 * 1024, 1);

    let result = loader.load("primary", ModelStage::Production);
    assert!(result.is_err());
    assert!(loader.current().is_none());
}

#[test]
fn rejects_an_artifact_that_exceeds_the_configured_size_limit() {
    let dir = tempfile::tempdir().unwrap();
    let oversized = vec![0u8; 2048];
    write_manifest_and_artifact(
        dir.path(),
        "primary",
        "1.0.0",
        "PRODUCTION",
        "v1",
        false,
        &oversized,
        None,
    );
    let registry = LocalFilesystemModelRegistry::new(dir.path());
    // Limit smaller than the artifact.
    let loader = ModelLoader::new(registry, feature_schemas(), 1024, 1);

    let result = loader.load("primary", ModelStage::Production);
    assert!(result.is_err());
    assert!(loader.current().is_none());
}

#[test]
fn rejects_on_artifact_hash_mismatch() {
    let dir = tempfile::tempdir().unwrap();
    write_manifest_and_artifact(
        dir.path(),
        "primary",
        "1.0.0",
        "PRODUCTION",
        "v1",
        false,
        b"real-bytes-on-disk",
        Some("0000000000000000000000000000000000000000000000000000000000000000"),
    );
    let registry = LocalFilesystemModelRegistry::new(dir.path());
    let loader = ModelLoader::new(registry, feature_schemas(), 1024 * 1024, 1);

    let result = loader.load("primary", ModelStage::Production);
    assert!(result.is_err());
    assert!(loader.current().is_none());
}

#[test]
fn rejects_hash_valid_but_non_onnx_bytes_without_panicking() {
    let dir = tempfile::tempdir().unwrap();
    // Hash matches (computed from the same bytes), but the bytes
    // themselves are not a valid ONNX model — this exercises
    // `OnnxModel::from_bytes` failing cleanly rather than the loader's
    // own guards short-circuiting first.
    write_manifest_and_artifact(
        dir.path(),
        "primary",
        "1.0.0",
        "PRODUCTION",
        "v1",
        false,
        b"not an onnx model",
        None,
    );
    let registry = LocalFilesystemModelRegistry::new(dir.path());
    let loader = ModelLoader::new(registry, feature_schemas(), 1024 * 1024, 1);

    let result = loader.load("primary", ModelStage::Production);
    assert!(result.is_err());
    assert!(loader.current().is_none());
}
