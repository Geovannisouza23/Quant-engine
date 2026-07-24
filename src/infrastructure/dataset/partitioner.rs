use std::path::{Path, PathBuf};

use crate::domain::dataset::DataPartition;
use crate::infrastructure::storage::{StorageError, safe_join};

/// Turns `DataPartition::to_path_segments()` (pure domain string logic)
/// into an actual filesystem path under `export_root`, through the same
/// `safe_join` guard every other filesystem-touching adapter uses.
pub fn partition_path(
    export_root: &Path,
    partition: &DataPartition,
) -> Result<PathBuf, StorageError> {
    let relative: PathBuf = partition.to_path_segments().into_iter().collect();
    safe_join(export_root, &relative)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::dataset::{DatasetName, DatasetVersion};
    use crate::domain::market::{Symbol, Timeframe};

    #[test]
    fn builds_the_documented_layout_under_the_export_root() {
        let partition = DataPartition {
            dataset_name: DatasetName::new("signal-filter").unwrap(),
            dataset_version: DatasetVersion::new("v1").unwrap(),
            symbol: Symbol::new("BTCUSDT").unwrap(),
            timeframe: Timeframe::M1,
            year: 2026,
            month: 7,
            day: 23,
        };
        let path = partition_path(Path::new("/data/datasets"), &partition).unwrap();
        assert_eq!(
            path,
            Path::new(
                "/data/datasets/signal-filter/v1/symbol=BTCUSDT/timeframe=1m/year=2026/month=07/day=23"
            )
        );
    }
}
