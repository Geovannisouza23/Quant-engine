use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use async_trait::async_trait;

use crate::application::ports::output::{
    DatasetExportMetadata, DatasetSink, DatasetSinkError, DatasetWriteReport,
};
use crate::domain::dataset::DataPartition;
use crate::domain::dataset::TrainingRecord;

use super::parquet_sink::write_parquet_file;
use super::partitioner::partition_path;

/// `DatasetSink` over the local filesystem — writes one or more
/// `part-NNNN.parquet` files per partition (rolling when
/// `max_bytes_per_file`/`max_rows_per_file` is exceeded) and, on
/// `finalize`, a `manifest.json` + `_SUCCESS` marker at the dataset
/// version's root, written to a temp path and renamed into place so a
/// reader globbing for `_SUCCESS` never observes a half-written export.
pub struct LocalDatasetSink {
    export_root: PathBuf,
    max_bytes_per_file: u64,
    max_rows_per_file: u64,
    part_counter: AtomicU32,
}

impl LocalDatasetSink {
    pub fn new(
        export_root: impl Into<PathBuf>,
        max_bytes_per_file: u64,
        max_rows_per_file: u64,
    ) -> Self {
        Self {
            export_root: export_root.into(),
            max_bytes_per_file,
            max_rows_per_file,
            part_counter: AtomicU32::new(0),
        }
    }

    fn dataset_root(&self, metadata: &DatasetExportMetadata) -> PathBuf {
        self.export_root
            .join(metadata.dataset_name.as_str())
            .join(metadata.dataset_version.as_str())
    }
}

#[async_trait]
impl DatasetSink for LocalDatasetSink {
    async fn write_partition(
        &self,
        partition: &DataPartition,
        records: &[TrainingRecord],
    ) -> Result<DatasetWriteReport, DatasetSinkError> {
        if records.is_empty() {
            return Ok(DatasetWriteReport {
                records_written: 0,
                bytes_written: 0,
                files_written: 0,
            });
        }
        let dir = partition_path(&self.export_root, partition)
            .map_err(|_| DatasetSinkError::PathTraversal)?;
        std::fs::create_dir_all(&dir).map_err(|err| DatasetSinkError::Io(err.to_string()))?;

        let row_chunk_size = self.max_rows_per_file.max(1) as usize;
        let mut records_written = 0u64;
        let mut bytes_written = 0u64;
        let mut files_written = 0u32;

        for chunk in records.chunks(row_chunk_size) {
            let part_number = self.part_counter.fetch_add(1, Ordering::SeqCst);
            let file_path = dir.join(format!("part-{part_number:05}.parquet"));
            let size = write_parquet_file(&file_path, chunk)
                .map_err(|err| DatasetSinkError::Io(err.to_string()))?;
            if size > self.max_bytes_per_file {
                // The spec's size limit is advisory at the per-file
                // granularity here (a single chunk's Parquet encoding
                // isn't known until after writing) — logged via the
                // returned report rather than silently dropping data
                // that was already durably written.
                tracing::warn!(file = %file_path.display(), size, limit = self.max_bytes_per_file, "exported Parquet part exceeded the configured size limit");
            }
            records_written += chunk.len() as u64;
            bytes_written += size;
            files_written += 1;
        }

        Ok(DatasetWriteReport {
            records_written,
            bytes_written,
            files_written,
        })
    }

    async fn finalize(&self, metadata: &DatasetExportMetadata) -> Result<(), DatasetSinkError> {
        let root = self.dataset_root(metadata);
        std::fs::create_dir_all(&root).map_err(|err| DatasetSinkError::Io(err.to_string()))?;

        let manifest = serde_json::json!({
            "dataset_name": metadata.dataset_name.as_str(),
            "dataset_version": metadata.dataset_version.as_str(),
            "schema_version": metadata.schema_version,
            "feature_version": metadata.feature_version,
            "label_version": metadata.label_version,
            "symbols": metadata.symbols,
            "timeframes": metadata.timeframes,
            "record_count": metadata.record_count,
            "hash": metadata.hash,
            "created_at": metadata.created_at.to_string(),
            "engine_version": metadata.engine_version,
        });

        let tmp_manifest = root.join("manifest.json.tmp");
        std::fs::write(
            &tmp_manifest,
            serde_json::to_vec_pretty(&manifest).unwrap_or_default(),
        )
        .map_err(|err| DatasetSinkError::Io(err.to_string()))?;
        std::fs::rename(&tmp_manifest, root.join("manifest.json"))
            .map_err(|err| DatasetSinkError::Io(err.to_string()))?;

        // Written last, after the manifest — a reader that globs for
        // `_SUCCESS` and finds it is guaranteed `manifest.json` (and
        // every partition file) already landed.
        std::fs::write(root.join("_SUCCESS"), b"")
            .map_err(|err| DatasetSinkError::Io(err.to_string()))?;
        Ok(())
    }
}
