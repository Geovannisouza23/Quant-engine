use crate::domain::market::{Symbol, Timeframe};

use super::dataset_version::{DatasetName, DatasetVersion};

/// The identity of one Parquet partition. Domain owns only the *shape*
/// of the path as plain strings — `infrastructure::dataset::partitioner`
/// is the only place that turns this into an actual filesystem `Path`
/// (and the only place that runs it through the `safe_join` path-
/// traversal guard).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataPartition {
    pub dataset_name: DatasetName,
    pub dataset_version: DatasetVersion,
    pub symbol: Symbol,
    pub timeframe: Timeframe,
    pub year: u16,
    pub month: u8,
    pub day: u8,
}

impl DataPartition {
    /// `{dataset_name}/{dataset_version}/symbol={symbol}/timeframe={timeframe}/year={year}/month={month}/day={day}`
    /// — exactly the layout the spec requires, joined by the caller onto
    /// a configured `datasets/` root.
    pub fn to_path_segments(&self) -> Vec<String> {
        vec![
            self.dataset_name.as_str().to_string(),
            self.dataset_version.as_str().to_string(),
            format!("symbol={}", self.symbol.as_str()),
            format!("timeframe={}", self.timeframe.as_str()),
            format!("year={:04}", self.year),
            format!("month={:02}", self.month),
            format!("day={:02}", self.day),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn produces_the_documented_layout() {
        let partition = DataPartition {
            dataset_name: DatasetName::new("signal-filter").unwrap(),
            dataset_version: DatasetVersion::new("v1").unwrap(),
            symbol: Symbol::new("BTCUSDT").unwrap(),
            timeframe: Timeframe::M1,
            year: 2026,
            month: 7,
            day: 23,
        };
        assert_eq!(
            partition.to_path_segments(),
            vec![
                "signal-filter",
                "v1",
                "symbol=BTCUSDT",
                "timeframe=1m",
                "year=2026",
                "month=07",
                "day=23"
            ]
        );
    }
}
