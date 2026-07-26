//! End-to-end proof that live label computation works, without needing
//! real wall-clock time to pass: readiness in
//! `LabelPendingDecisionsUseCase` is decided by candle data coverage
//! (`CandleHistory`), not `Clock::now()` — seeding a history that
//! already spans past the label horizon makes a record immediately
//! labelable. Complements `infrastructure::dataset::parquet_sink`'s own
//! round-trip test and `tests/dataset/main.rs`'s `DatasetSink` test,
//! neither of which exercises a genuinely labeled record end to end.

use std::sync::Arc;

use arrow::array::Array;
use chrono::{DateTime, Datelike};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;

use quant_engine::application::ports::output::{
    CandleHistory, DatasetExportMetadata, DatasetSink, DecisionRepository,
};
use quant_engine::application::usecase::LabelPendingDecisionsUseCase;
use quant_engine::domain::dataset::{
    DataPartition, DatasetName, DatasetVersion, LabelVersion, TrainingRecord,
};
use quant_engine::domain::decision::{DecisionContext, DecisionOutcome, QuantitativeDecision};
use quant_engine::domain::feature::{
    Feature, FeatureName, FeatureSet, FeatureValue, FeatureVersion,
};
use quant_engine::domain::market::{
    Candle, MarketDataQualityReport, MarketRegime, Symbol, Timeframe,
};
use quant_engine::domain::services::DefaultRegimeDetector;
use quant_engine::domain::shared::{Id, Percentage, Price, Quantity, Timestamp};
use quant_engine::domain::signal::{
    Confidence, EntryPrice, PriceLevels, SignalAction, StopPrice, TargetPrice,
};
use quant_engine::domain::strategy::{StrategyName, StrategyVersion};
use quant_engine::infrastructure::dataset::LocalDatasetSink;
use quant_engine::infrastructure::repository::memory::{
    InMemoryCandleHistory, InMemoryDecisionRepository,
};

fn candle(symbol: &Symbol, timeframe: Timeframe, minute: i64, close: Decimal) -> Candle {
    let open_time = Timestamp::new(DateTime::from_timestamp(minute * 60, 0).unwrap());
    let close_time = Timestamp::new(DateTime::from_timestamp((minute + 1) * 60, 0).unwrap());
    Candle::new(
        symbol.clone(),
        timeframe,
        open_time,
        close_time,
        Price::new(close).unwrap(),
        Price::new(close + dec!(1)).unwrap(),
        Price::new(close - dec!(1)).unwrap(),
        Price::new(close).unwrap(),
        Quantity::new(dec!(1)).unwrap(),
        true,
    )
    .unwrap()
}

fn sample_feature_set(symbol: &Symbol, observation_timestamp: Timestamp) -> FeatureSet {
    FeatureSet {
        feature_set_id: Id::generate(),
        schema_version: FeatureVersion::new("v1").unwrap(),
        symbol: symbol.clone(),
        timeframe: Timeframe::M1,
        observation_timestamp,
        calculation_timestamp: observation_timestamp,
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
            quality_score: Percentage::new(Decimal::ONE),
            warnings: Vec::new(),
        },
        source_data_version: "test".to_string(),
    }
}

/// A `Buy` decision with a real `proposed_levels` — entry pinned at
/// `entry`, stop/target arbitrary but plausible, exactly the shape
/// `EvaluateMarketSignalUseCase` now persists for real.
fn buy_record(symbol: &Symbol, observation_timestamp: Timestamp, entry: Decimal) -> TrainingRecord {
    TrainingRecord {
        record_id: Id::generate(),
        symbol: symbol.clone(),
        timeframe: Timeframe::M1,
        strategy_name: StrategyName::new("momentum").unwrap(),
        strategy_version: StrategyVersion::new("1.0.0").unwrap(),
        observation_timestamp,
        decision: QuantitativeDecision {
            decision_id: Id::generate(),
            signal_id: Id::generate(),
            action: SignalAction::Buy,
            raw_confidence: Confidence::new(dec!(0.7)).unwrap(),
            adjusted_confidence: Confidence::new(dec!(0.7)).unwrap(),
            model_prediction: None,
            rejection_reason: None,
            proposed_levels: Some(PriceLevels {
                entry: EntryPrice::new(Price::new(entry).unwrap()),
                stop: StopPrice::new(Price::new(entry - dec!(5)).unwrap()),
                target: TargetPrice::new(Price::new(entry + dec!(20)).unwrap()),
            }),
        },
        decision_context: DecisionContext {
            feature_set: sample_feature_set(symbol, observation_timestamp),
            news: None,
            regime: MarketRegime::TrendingUp,
        },
        outcome: DecisionOutcome::not_executed(),
        label: None,
    }
}

#[tokio::test]
async fn labels_a_record_once_the_horizon_is_covered_and_it_is_exportable() {
    let symbol = Symbol::new("BTCUSDT").unwrap();
    let decisions = Arc::new(InMemoryDecisionRepository::new());
    let candle_history = Arc::new(InMemoryCandleHistory::new(1000));
    let regime_detector = Arc::new(DefaultRegimeDetector::default());

    // Decision observed exactly at candle minute 10's open (== minute
    // 9's close).
    let observation_timestamp = Timestamp::new(DateTime::from_timestamp(10 * 60, 0).unwrap());
    let record = buy_record(&symbol, observation_timestamp, dec!(100));
    decisions.save(&record).await.unwrap();

    // Trending-up series comfortably past the default 12-candle horizon.
    let candles: Vec<Candle> = (0..30)
        .map(|minute| {
            candle(
                &symbol,
                Timeframe::M1,
                minute,
                dec!(100) + Decimal::from(minute),
            )
        })
        .collect();
    candle_history
        .record(&symbol, Timeframe::M1, &candles)
        .await;

    let use_case = LabelPendingDecisionsUseCase::new(
        decisions.clone(),
        candle_history.clone(),
        regime_detector.clone(),
        LabelVersion::new("v1").unwrap(),
        12,
        100,
    );
    let summary = use_case.run_once().await;
    assert_eq!(summary.candidates, 1);
    assert_eq!(summary.labeled, 1);
    assert_eq!(summary.skipped_not_ready, 0);
    assert_eq!(summary.errors, 0);

    // Proven via the exact method `ExportDatasetUseCase` uses.
    let start = Timestamp::new(DateTime::from_timestamp(0, 0).unwrap());
    let end = Timestamp::new(DateTime::from_timestamp(3600, 0).unwrap());
    let exported = decisions
        .find_in_range(&symbol, Timeframe::M1, start, end)
        .await
        .unwrap();
    assert_eq!(exported.len(), 1);
    let labeled = &exported[0];
    assert!(labeled.is_labeled());
    let label = labeled.label.as_ref().unwrap();
    assert_eq!(label.profitable_trade, Some(true));
    assert!(label.net_return.unwrap() > Decimal::ZERO);
    assert!(label.forward_return_n_candles.unwrap() > Decimal::ZERO);

    // Round-trip through a real Parquet write + read — the strongest
    // proof that training-pipeline's `ValidateLabelSchema` would no
    // longer see `no_labeled_records` against a real export.
    let dir = tempfile::tempdir().unwrap();
    let sink = LocalDatasetSink::new(dir.path(), 128 * 1024 * 1024, 1_000_000);
    let dataset_name = DatasetName::new("labeling-test").unwrap();
    let dataset_version = DatasetVersion::new("v1").unwrap();
    let today = observation_timestamp.value();
    let partition = DataPartition {
        dataset_name: dataset_name.clone(),
        dataset_version: dataset_version.clone(),
        symbol: symbol.clone(),
        timeframe: Timeframe::M1,
        year: today.year() as u16,
        month: today.month() as u8,
        day: today.day() as u8,
    };
    sink.write_partition(&partition, &exported).await.unwrap();
    sink.finalize(&DatasetExportMetadata {
        dataset_name,
        dataset_version,
        schema_version: "v1".to_string(),
        feature_version: "v1".to_string(),
        label_version: "v1".to_string(),
        symbols: vec!["BTCUSDT".to_string()],
        timeframes: vec!["1m".to_string()],
        record_count: 1,
        hash: "test-hash".to_string(),
        created_at: Timestamp::now(),
        engine_version: "test".to_string(),
    })
    .await
    .unwrap();

    let part_dir = dir
        .path()
        .join("labeling-test")
        .join("v1")
        .join("symbol=BTCUSDT")
        .join("timeframe=1m")
        .join(format!("year={:04}", today.year()))
        .join(format!("month={:02}", today.month()))
        .join(format!("day={:02}", today.day()));
    let part_file = part_dir.join("part-00000.parquet");
    let file = std::fs::File::open(&part_file).unwrap();
    let reader = parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder::try_new(file)
        .unwrap()
        .build()
        .unwrap();
    let batches: Vec<_> = reader.map(|b| b.unwrap()).collect();
    assert_eq!(batches.len(), 1);
    let batch = &batches[0];

    let profitable = batch
        .column_by_name("profitable_trade")
        .unwrap()
        .as_any()
        .downcast_ref::<arrow::array::BooleanArray>()
        .unwrap();
    assert!(!profitable.is_null(0));
    assert!(profitable.value(0));

    let net_return = batch
        .column_by_name("net_return")
        .unwrap()
        .as_any()
        .downcast_ref::<arrow::array::StringArray>()
        .unwrap();
    assert!(!net_return.is_null(0));

    let label_version = batch
        .column_by_name("label_version")
        .unwrap()
        .as_any()
        .downcast_ref::<arrow::array::StringArray>()
        .unwrap();
    assert_eq!(label_version.value(0), "v1");
}

#[tokio::test]
async fn does_not_permanently_stamp_a_record_labeled_before_the_horizon_exists() {
    let symbol = Symbol::new("BTCUSDT").unwrap();
    let decisions = Arc::new(InMemoryDecisionRepository::new());
    let candle_history = Arc::new(InMemoryCandleHistory::new(1000));
    let regime_detector = Arc::new(DefaultRegimeDetector::default());

    let observation_timestamp = Timestamp::new(DateTime::from_timestamp(10 * 60, 0).unwrap());
    let record = buy_record(&symbol, observation_timestamp, dec!(100));
    decisions.save(&record).await.unwrap();

    // Seed history only up to just past the horizon *start* — nowhere
    // near covering the full 12-candle horizon.
    let early_candles: Vec<Candle> = (0..12)
        .map(|minute| candle(&symbol, Timeframe::M1, minute, dec!(100)))
        .collect();
    candle_history
        .record(&symbol, Timeframe::M1, &early_candles)
        .await;

    let use_case = LabelPendingDecisionsUseCase::new(
        decisions.clone(),
        candle_history.clone(),
        regime_detector.clone(),
        LabelVersion::new("v1").unwrap(),
        12,
        100,
    );
    let summary = use_case.run_once().await;
    assert_eq!(
        summary.labeled, 0,
        "must not label before the horizon is covered"
    );
    assert_eq!(summary.skipped_not_ready, 1);

    let still_pending = decisions.get(record.record_id).await.unwrap().unwrap();
    assert!(
        still_pending.label.is_none(),
        "record must stay pending, not get permanently stamped with an empty label"
    );

    // Extend the history to cover the full horizon — the retry path
    // must now succeed.
    let later_candles: Vec<Candle> = (12..30)
        .map(|minute| {
            candle(
                &symbol,
                Timeframe::M1,
                minute,
                dec!(100) + Decimal::from(minute),
            )
        })
        .collect();
    candle_history
        .record(&symbol, Timeframe::M1, &later_candles)
        .await;

    let summary2 = use_case.run_once().await;
    assert_eq!(
        summary2.labeled, 1,
        "should label now that the horizon is covered"
    );
    let now_labeled = decisions.get(record.record_id).await.unwrap().unwrap();
    assert!(now_labeled.label.is_some());
}
