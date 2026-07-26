//! End-to-end `DatasetSink` test: writes two partitions of
//! `TrainingRecord`s through `LocalDatasetSink`, finalizes the export,
//! and verifies the on-disk layout a training pipeline actually
//! depends on — real Parquet files under
//! `{name}/{version}/symbol=.../timeframe=.../year=.../month=.../day=...`,
//! a `manifest.json`, and a `_SUCCESS` marker written last. Complements
//! (does not replace) `infrastructure::dataset::parquet_sink`'s own
//! inline round-trip test, which only covers the Arrow/Parquet encoding
//! in isolation.

use std::fs::File;

use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use rust_decimal_macros::dec;

use quant_engine::application::ports::output::{DatasetExportMetadata, DatasetSink};
use quant_engine::domain::dataset::{DataPartition, DatasetName, DatasetVersion, TrainingRecord};
use quant_engine::domain::decision::{DecisionContext, DecisionOutcome, QuantitativeDecision};
use quant_engine::domain::feature::{
    Feature, FeatureName, FeatureSet, FeatureValue, FeatureVersion,
};
use quant_engine::domain::market::{MarketDataQualityReport, MarketRegime, Symbol, Timeframe};
use quant_engine::domain::shared::{Id, Percentage, Timestamp};
use quant_engine::domain::signal::{Confidence, SignalAction};
use quant_engine::domain::strategy::{StrategyName, StrategyVersion};
use quant_engine::infrastructure::dataset::LocalDatasetSink;

fn sample_record(symbol: &str) -> TrainingRecord {
    let feature_set = FeatureSet {
        feature_set_id: Id::generate(),
        schema_version: FeatureVersion::new("v1").unwrap(),
        symbol: Symbol::new(symbol).unwrap(),
        timeframe: Timeframe::M1,
        observation_timestamp: Timestamp::now(),
        calculation_timestamp: Timestamp::now(),
        features: vec![Feature::present(
            FeatureName::Rsi14,
            FeatureValue::Numeric(dec!(55.2)),
        )],
        quality: MarketDataQualityReport {
            total_candles: 100,
            valid_candles: 100,
            duplicate_candles: 0,
            gap_count: 0,
            out_of_order_candles: 0,
            stale_candles: 0,
            incomplete_candles: 0,
            quality_score: Percentage::new(rust_decimal::Decimal::ONE),
            warnings: Vec::new(),
        },
        source_data_version: "test".to_string(),
    };
    TrainingRecord {
        record_id: Id::generate(),
        symbol: Symbol::new(symbol).unwrap(),
        timeframe: Timeframe::M1,
        strategy_name: StrategyName::new("momentum").unwrap(),
        strategy_version: StrategyVersion::new("1.0.0").unwrap(),
        observation_timestamp: Timestamp::now(),
        decision: QuantitativeDecision {
            decision_id: Id::generate(),
            signal_id: Id::generate(),
            action: SignalAction::Buy,
            raw_confidence: Confidence::new(dec!(0.7)).unwrap(),
            adjusted_confidence: Confidence::new(dec!(0.7)).unwrap(),
            model_prediction: None,
            rejection_reason: None,
            proposed_levels: None,
        },
        decision_context: DecisionContext {
            feature_set,
            news: None,
            regime: MarketRegime::TrendingUp,
        },
        outcome: DecisionOutcome::not_executed(),
        label: None,
    }
}

#[tokio::test]
async fn writes_partitions_then_finalizes_with_manifest_and_success_marker() {
    let dir = tempfile::tempdir().unwrap();
    let sink = LocalDatasetSink::new(dir.path(), 128 * 1024 * 1024, 1_000_000);

    let dataset_name = DatasetName::new("signal-filter").unwrap();
    let dataset_version = DatasetVersion::new("v1").unwrap();
    let today = Timestamp::now().value();
    use chrono::Datelike;
    let partition = DataPartition {
        dataset_name: dataset_name.clone(),
        dataset_version: dataset_version.clone(),
        symbol: Symbol::new("BTCUSDT").unwrap(),
        timeframe: Timeframe::M1,
        year: today.year() as u16,
        month: today.month() as u8,
        day: today.day() as u8,
    };

    let records = vec![
        sample_record("BTCUSDT"),
        sample_record("BTCUSDT"),
        sample_record("BTCUSDT"),
    ];
    let report = sink.write_partition(&partition, &records).await.unwrap();
    assert_eq!(report.records_written, 3);
    assert_eq!(report.files_written, 1);
    assert!(report.bytes_written > 0);

    let metadata = DatasetExportMetadata {
        dataset_name: dataset_name.clone(),
        dataset_version: dataset_version.clone(),
        schema_version: "v1".to_string(),
        feature_version: "v1".to_string(),
        label_version: "v1".to_string(),
        symbols: vec!["BTCUSDT".to_string()],
        timeframes: vec!["1m".to_string()],
        record_count: 3,
        hash: "test-hash".to_string(),
        created_at: Timestamp::now(),
        engine_version: "test".to_string(),
    };
    sink.finalize(&metadata).await.unwrap();

    let root = dir.path().join("signal-filter").join("v1");
    assert!(
        root.join("manifest.json").is_file(),
        "manifest.json should exist"
    );
    assert!(
        root.join("_SUCCESS").is_file(),
        "_SUCCESS marker should exist"
    );

    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(root.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(manifest["record_count"], 3);
    assert_eq!(manifest["dataset_name"], "signal-filter");

    // The one Parquet part file actually exists and round-trips through
    // the Arrow reader with the expected row count.
    let part_dir = dir
        .path()
        .join("signal-filter")
        .join("v1")
        .join("symbol=BTCUSDT")
        .join("timeframe=1m")
        .join(format!("year={:04}", today.year()))
        .join(format!("month={:02}", today.month()))
        .join(format!("day={:02}", today.day()));
    let part_file = part_dir.join("part-00000.parquet");
    assert!(
        part_file.is_file(),
        "expected {} to exist",
        part_file.display()
    );

    let file = File::open(&part_file).unwrap();
    let reader = ParquetRecordBatchReaderBuilder::try_new(file)
        .unwrap()
        .build()
        .unwrap();
    let total_rows: usize = reader.map(|batch| batch.unwrap().num_rows()).sum();
    assert_eq!(total_rows, 3);
}

#[tokio::test]
async fn rolls_over_to_a_new_file_once_max_rows_per_file_is_exceeded() {
    let dir = tempfile::tempdir().unwrap();
    let sink = LocalDatasetSink::new(dir.path(), 128 * 1024 * 1024, 2);

    let partition = DataPartition {
        dataset_name: DatasetName::new("signal-filter").unwrap(),
        dataset_version: DatasetVersion::new("v1").unwrap(),
        symbol: Symbol::new("ETHUSDT").unwrap(),
        timeframe: Timeframe::M1,
        year: 2026,
        month: 1,
        day: 1,
    };
    let records: Vec<TrainingRecord> = (0..5).map(|_| sample_record("ETHUSDT")).collect();
    let report = sink.write_partition(&partition, &records).await.unwrap();

    // 5 records, capped at 2 per file: 3 files (2 + 2 + 1).
    assert_eq!(report.records_written, 5);
    assert_eq!(report.files_written, 3);
}

#[tokio::test]
async fn writing_an_empty_partition_is_a_no_op() {
    let dir = tempfile::tempdir().unwrap();
    let sink = LocalDatasetSink::new(dir.path(), 128 * 1024 * 1024, 1_000_000);
    let partition = DataPartition {
        dataset_name: DatasetName::new("signal-filter").unwrap(),
        dataset_version: DatasetVersion::new("v1").unwrap(),
        symbol: Symbol::new("BTCUSDT").unwrap(),
        timeframe: Timeframe::M1,
        year: 2026,
        month: 1,
        day: 1,
    };
    let report = sink.write_partition(&partition, &[]).await.unwrap();
    assert_eq!(report.records_written, 0);
    assert_eq!(report.files_written, 0);
}
