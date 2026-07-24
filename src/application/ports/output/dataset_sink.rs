use async_trait::async_trait;
use thiserror::Error;

use crate::domain::dataset::{DataPartition, DatasetName, DatasetVersion, TrainingRecord};
use crate::domain::shared::Timestamp;

#[derive(Debug, Error)]
pub enum DatasetSinkError {
    #[error("dataset export exceeded the configured size limit: {written} > {limit} bytes")]
    SizeLimitExceeded { written: u64, limit: u64 },
    #[error("dataset sink I/O error: {0}")]
    Io(String),
    #[error("path traversal rejected for partition path")]
    PathTraversal,
}

#[derive(Debug, Clone)]
pub struct DatasetWriteReport {
    pub records_written: u64,
    pub bytes_written: u64,
    pub files_written: u32,
}

#[derive(Debug, Clone)]
pub struct DatasetExportMetadata {
    pub dataset_name: DatasetName,
    pub dataset_version: DatasetVersion,
    pub schema_version: String,
    pub feature_version: String,
    pub label_version: String,
    pub symbols: Vec<String>,
    pub timeframes: Vec<String>,
    pub record_count: u64,
    pub hash: String,
    pub created_at: Timestamp,
    pub engine_version: String,
}

/// Writes `TrainingRecord`s to Parquet, partitioned exactly as
/// `DataPartition::to_path_segments` describes.
/// `infrastructure::dataset::{parquet_sink,local_sink,partitioner}`
/// implement it; `finalize` is called once, after every partition for a
/// dataset version has succeeded, and is what makes the
/// `manifest.json`/`_SUCCESS` marker (write-to-temp-then-rename) appear
/// — a reader globbing for `_SUCCESS` never sees a half-written dataset.
#[async_trait]
pub trait DatasetSink: Send + Sync {
    async fn write_partition(
        &self,
        partition: &DataPartition,
        records: &[TrainingRecord],
    ) -> Result<DatasetWriteReport, DatasetSinkError>;
    async fn finalize(&self, metadata: &DatasetExportMetadata) -> Result<(), DatasetSinkError>;
}
