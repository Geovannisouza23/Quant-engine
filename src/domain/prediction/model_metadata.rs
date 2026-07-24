use crate::domain::feature::FeatureVersion;

use super::model_name::ModelName;
use super::model_version::ModelVersion;

/// Only the three states the Quant Engine is ever allowed to *load* —
/// the full lifecycle (`DRAFT -> TRAINED -> VALIDATING -> REJECTED ->
/// PAPER_TRADING -> SHADOW -> APPROVED -> CANARY -> PRODUCTION ->
/// RETIRED`) lives entirely in the external Model Registry
/// (`infrastructure::model::registry`); this crate never constructs, nor
/// needs to represent, any of the other states — it can only ever read
/// a model that has already reached one of these three.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelStage {
    Approved,
    Canary,
    Production,
}

impl ModelStage {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Approved => "APPROVED",
            Self::Canary => "CANARY",
            Self::Production => "PRODUCTION",
        }
    }
}

/// Pure domain metadata about a loaded model — no `serde` (the on-disk
/// `metadata.json` shape and the wire `GetModelMetadataResponse` shape
/// each map into/out of this at their own boundary, never sharing a
/// derive with it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelMetadata {
    pub name: ModelName,
    pub version: ModelVersion,
    pub stage: ModelStage,
    pub feature_schema_version: FeatureVersion,
    pub artifact_sha256: String,
    pub retired: bool,
}

impl ModelMetadata {
    /// Whether this metadata describes a model the engine may currently
    /// load for inference — the one place the "never promote, only read
    /// already-approved states" rule is mechanically enforced in code.
    pub fn is_loadable(&self) -> bool {
        !self.retired
    }
}
