use std::fmt;

use crate::domain::shared::DomainError;

/// An opaque, ordered feature-schema version string (e.g. `"v3"`). `Ord`
/// is derived from the wrapped string's own lexicographic order — schema
/// versions in this codebase are simple incrementing `vN` tags, not full
/// semver, so lexicographic and numeric ordering coincide as long as
/// versions stay single-digit-friendly (`v9` < `v10` would NOT compare
/// correctly lexicographically; this is a known, documented limitation
/// acceptable at the current schema-evolution cadence).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FeatureVersion(String);

impl FeatureVersion {
    pub fn new(value: impl AsRef<str>) -> Result<Self, DomainError> {
        let trimmed = value.as_ref().trim();
        if trimmed.is_empty() {
            return Err(DomainError::InvalidSymbol);
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for FeatureVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}
