use std::path::{Path, PathBuf};

use async_trait::async_trait;

use crate::application::ports::output::{ObjectStorage, ObjectStorageError};

use super::object_storage::safe_join;

pub struct LocalObjectStorage {
    root: PathBuf,
}

impl LocalObjectStorage {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn resolve(&self, relative_path: &str) -> Result<PathBuf, ObjectStorageError> {
        safe_join(&self.root, Path::new(relative_path))
            .map_err(|err| ObjectStorageError::PathTraversal(err.to_string()))
    }
}

#[async_trait]
impl ObjectStorage for LocalObjectStorage {
    async fn put_bytes(&self, relative_path: &str, data: &[u8]) -> Result<(), ObjectStorageError> {
        let path = self.resolve(relative_path)?;
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|err| ObjectStorageError::Io(err.to_string()))?;
        }
        tokio::fs::write(&path, data)
            .await
            .map_err(|err| ObjectStorageError::Io(err.to_string()))
    }

    async fn get_bytes(&self, relative_path: &str) -> Result<Vec<u8>, ObjectStorageError> {
        let path = self.resolve(relative_path)?;
        tokio::fs::read(&path).await.map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                ObjectStorageError::NotFound(relative_path.to_string())
            } else {
                ObjectStorageError::Io(err.to_string())
            }
        })
    }

    async fn exists(&self, relative_path: &str) -> Result<bool, ObjectStorageError> {
        let path = self.resolve(relative_path)?;
        Ok(tokio::fs::try_exists(&path)
            .await
            .map_err(|err| ObjectStorageError::Io(err.to_string()))?)
    }

    async fn list_prefix(&self, prefix: &str) -> Result<Vec<String>, ObjectStorageError> {
        let dir = self.resolve(prefix)?;
        let mut entries = Vec::new();
        let Ok(mut read_dir) = tokio::fs::read_dir(&dir).await else {
            return Ok(entries);
        };
        while let Some(entry) = read_dir
            .next_entry()
            .await
            .map_err(|err| ObjectStorageError::Io(err.to_string()))?
        {
            if let Ok(relative) = entry.path().strip_prefix(&self.root) {
                entries.push(relative.display().to_string());
            }
        }
        Ok(entries)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn write_then_read_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let storage = LocalObjectStorage::new(dir.path());
        storage.put_bytes("a/b.txt", b"hello").await.unwrap();
        let data = storage.get_bytes("a/b.txt").await.unwrap();
        assert_eq!(data, b"hello");
    }

    #[tokio::test]
    async fn missing_object_is_not_found() {
        let dir = tempfile::tempdir().unwrap();
        let storage = LocalObjectStorage::new(dir.path());
        let result = storage.get_bytes("missing.txt").await;
        assert!(matches!(result, Err(ObjectStorageError::NotFound(_))));
    }

    #[tokio::test]
    async fn rejects_traversal_attempts() {
        let dir = tempfile::tempdir().unwrap();
        let storage = LocalObjectStorage::new(dir.path());
        let result = storage.put_bytes("../escape.txt", b"nope").await;
        assert!(matches!(result, Err(ObjectStorageError::PathTraversal(_))));
    }
}
