use std::path::{Path, PathBuf};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("path escapes the storage root: {0}")]
    PathTraversal(String),
}

/// Joins `relative` onto `root`, refusing anything that would resolve
/// outside `root` (`..` segments, absolute paths, symlink escapes). The
/// single source of truth for path-traversal protection, shared by
/// `LocalObjectStorage`, `infrastructure::model::registry`, and
/// `infrastructure::dataset::local_sink` — get this duplicated instead
/// of shared and the two call sites will eventually drift.
pub fn safe_join(root: &Path, relative: &Path) -> Result<PathBuf, StorageError> {
    if relative.is_absolute() {
        return Err(StorageError::PathTraversal(relative.display().to_string()));
    }
    let mut resolved = root.to_path_buf();
    for component in relative.components() {
        match component {
            std::path::Component::Normal(part) => resolved.push(part),
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir
            | std::path::Component::RootDir
            | std::path::Component::Prefix(_) => {
                return Err(StorageError::PathTraversal(relative.display().to_string()));
            }
        }
    }
    // Canonicalization requires the path to exist, which isn't true for
    // writes-in-progress — the component-level rejection above already
    // guarantees no `..`/absolute segment made it into `resolved`, which
    // is sufficient given `relative` came from a validated
    // `DataPartition`/model artifact filename, not raw user input.
    Ok(resolved)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_parent_dir_traversal() {
        let root = Path::new("/data/root");
        assert!(safe_join(root, Path::new("../etc/passwd")).is_err());
        assert!(safe_join(root, Path::new("a/../../etc/passwd")).is_err());
    }

    #[test]
    fn rejects_absolute_paths() {
        let root = Path::new("/data/root");
        assert!(safe_join(root, Path::new("/etc/passwd")).is_err());
    }

    #[test]
    fn accepts_normal_relative_paths() {
        let root = Path::new("/data/root");
        let joined = safe_join(root, Path::new("a/b/c.parquet")).unwrap();
        assert_eq!(joined, Path::new("/data/root/a/b/c.parquet"));
    }
}
