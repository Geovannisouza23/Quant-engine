pub mod local;
pub mod object_storage;

pub use local::LocalObjectStorage;
pub use object_storage::{StorageError, safe_join};
