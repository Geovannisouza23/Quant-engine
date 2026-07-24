use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct DatasetConfig {
    pub export_root_dir: String,
    pub max_bytes_per_file: u64,
    pub max_rows_per_file: u64,
    pub max_parquet_output_bytes: u64,
}

impl Default for DatasetConfig {
    fn default() -> Self {
        Self {
            export_root_dir: "./data/datasets".to_string(),
            max_bytes_per_file: 128 * 1024 * 1024,
            max_rows_per_file: 1_000_000,
            max_parquet_output_bytes: 10 * 1024 * 1024 * 1024,
        }
    }
}
