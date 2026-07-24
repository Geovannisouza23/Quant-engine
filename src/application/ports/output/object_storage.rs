use async_trait::async_trait;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ObjectStorageError {
    #[error("object not found: {0}")]
    NotFound(String),
    #[error("path traversal rejected: {0}")]
    PathTraversal(String),
    #[error("object storage I/O error: {0}")]
    Io(String),
}

/// Generic blob storage — the shared primitive both
/// `infrastructure::storage::LocalObjectStorage` and, transitively, the
/// model-registry and dataset-sink adapters build on. Every path here is
/// relative to the adapter's own configured root and is expected to be
/// run through a `safe_join`-style guard by the implementation before
/// touching the filesystem — this port's contract is "no path may escape
/// the root," not just "here is a raw path."
#[async_trait]
pub trait ObjectStorage: Send + Sync {
    async fn put_bytes(&self, relative_path: &str, data: &[u8]) -> Result<(), ObjectStorageError>;
    async fn get_bytes(&self, relative_path: &str) -> Result<Vec<u8>, ObjectStorageError>;
    async fn exists(&self, relative_path: &str) -> Result<bool, ObjectStorageError>;
    async fn list_prefix(&self, prefix: &str) -> Result<Vec<String>, ObjectStorageError>;
}
