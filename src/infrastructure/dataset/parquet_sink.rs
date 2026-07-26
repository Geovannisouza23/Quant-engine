use std::fs::File;
use std::path::Path;
use std::sync::Arc;

use arrow::array::{BooleanArray, RecordBatch, StringArray};
use arrow::datatypes::{DataType, Field, Schema};
use parquet::arrow::ArrowWriter;
use parquet::basic::Compression;
use parquet::file::properties::WriterProperties;

use crate::domain::dataset::TrainingRecord;
use crate::domain::feature::FeatureValue;

/// The Parquet schema every export uses. Deliberately flat and
/// practical rather than a lossless mirror of the full nested
/// `TrainingRecord` domain tree: core decision/outcome/label fields get
/// their own typed column (what a training pipeline filters/joins on),
/// the full feature map is a single JSON-string column (`features_json`)
/// rather than one column per `FeatureName` — avoids a 34-column-wide,
/// schema-version-coupled table for a value most consumers will parse
/// into a dict/DataFrame row anyway.
pub fn schema() -> Arc<Schema> {
    Arc::new(Schema::new(vec![
        Field::new("record_id", DataType::Utf8, false),
        Field::new("decision_id", DataType::Utf8, false),
        Field::new("symbol", DataType::Utf8, false),
        Field::new("timeframe", DataType::Utf8, false),
        Field::new("observation_timestamp", DataType::Utf8, false),
        Field::new("action", DataType::Utf8, false),
        Field::new("strategy_name", DataType::Utf8, false),
        Field::new("strategy_version", DataType::Utf8, false),
        Field::new("raw_confidence", DataType::Utf8, false),
        Field::new("adjusted_confidence", DataType::Utf8, false),
        Field::new("feature_set_id", DataType::Utf8, false),
        Field::new("feature_schema_version", DataType::Utf8, false),
        Field::new("features_json", DataType::Utf8, false),
        Field::new("order_created", DataType::Boolean, false),
        Field::new("executed", DataType::Boolean, false),
        Field::new("entry_price", DataType::Utf8, true),
        Field::new("exit_price", DataType::Utf8, true),
        Field::new("quantity", DataType::Utf8, true),
        Field::new("fees", DataType::Utf8, true),
        Field::new("slippage", DataType::Utf8, true),
        Field::new("pnl", DataType::Utf8, true),
        Field::new("exit_reason", DataType::Utf8, true),
        Field::new("label_version", DataType::Utf8, true),
        Field::new("profitable_trade", DataType::Boolean, true),
        Field::new("net_return", DataType::Utf8, true),
        Field::new("forward_return_n_candles", DataType::Utf8, true),
    ]))
}

fn features_to_json(record: &TrainingRecord) -> String {
    let map: std::collections::BTreeMap<String, String> = record
        .decision_context
        .feature_set
        .features
        .iter()
        .filter_map(|f| {
            f.value
                .as_ref()
                .map(|v| (f.name.to_string(), feature_value_to_string(v)))
        })
        .collect();
    serde_json::to_string(&map).unwrap_or_else(|_| "{}".to_string())
}

fn feature_value_to_string(value: &FeatureValue) -> String {
    match value {
        FeatureValue::Numeric(d) => d.normalize().to_string(),
        FeatureValue::Categorical(s) => s.clone(),
        FeatureValue::Bool(b) => b.to_string(),
    }
}

pub fn records_to_batch(
    records: &[TrainingRecord],
) -> Result<RecordBatch, arrow::error::ArrowError> {
    let record_id: StringArray = records
        .iter()
        .map(|r| Some(r.record_id.to_string()))
        .collect();
    let decision_id: StringArray = records
        .iter()
        .map(|r| Some(r.decision.decision_id.to_string()))
        .collect();
    let symbol: StringArray = records.iter().map(|r| Some(r.symbol.to_string())).collect();
    let timeframe: StringArray = records
        .iter()
        .map(|r| Some(r.timeframe.to_string()))
        .collect();
    let observation_timestamp: StringArray = records
        .iter()
        .map(|r| Some(r.observation_timestamp.to_string()))
        .collect();
    let action: StringArray = records
        .iter()
        .map(|r| Some(r.decision.action.to_string()))
        .collect();
    let strategy_name: StringArray = records
        .iter()
        .map(|r| Some(r.strategy_name.to_string()))
        .collect();
    let strategy_version: StringArray = records
        .iter()
        .map(|r| Some(r.strategy_version.to_string()))
        .collect();
    let raw_confidence: StringArray = records
        .iter()
        .map(|r| Some(r.decision.raw_confidence.to_string()))
        .collect();
    let adjusted_confidence: StringArray = records
        .iter()
        .map(|r| Some(r.decision.adjusted_confidence.to_string()))
        .collect();
    let feature_set_id: StringArray = records
        .iter()
        .map(|r| Some(r.decision_context.feature_set.feature_set_id.to_string()))
        .collect();
    let feature_schema_version: StringArray = records
        .iter()
        .map(|r| Some(r.decision_context.feature_set.schema_version.to_string()))
        .collect();
    let features_json: StringArray = records.iter().map(|r| Some(features_to_json(r))).collect();
    let order_created: BooleanArray = records
        .iter()
        .map(|r| Some(r.outcome.order_created))
        .collect();
    let executed: BooleanArray = records.iter().map(|r| Some(r.outcome.executed)).collect();
    let entry_price: StringArray = records
        .iter()
        .map(|r| r.outcome.entry_price.map(|p| p.to_string()))
        .collect();
    let exit_price: StringArray = records
        .iter()
        .map(|r| r.outcome.exit_price.map(|p| p.to_string()))
        .collect();
    let quantity: StringArray = records
        .iter()
        .map(|r| r.outcome.quantity.map(|q| q.to_string()))
        .collect();
    let fees: StringArray = records
        .iter()
        .map(|r| r.outcome.fees.map(|v| v.normalize().to_string()))
        .collect();
    let slippage: StringArray = records
        .iter()
        .map(|r| r.outcome.slippage.map(|v| v.normalize().to_string()))
        .collect();
    let pnl: StringArray = records
        .iter()
        .map(|r| r.outcome.pnl.map(|v| v.normalize().to_string()))
        .collect();
    let exit_reason: StringArray = records
        .iter()
        .map(|r| r.outcome.exit_reason.map(|v| format!("{v:?}")))
        .collect();
    let label_version: StringArray = records
        .iter()
        .map(|r| r.label.as_ref().map(|l| l.label_version.to_string()))
        .collect();
    let profitable_trade: BooleanArray = records
        .iter()
        .map(|r| r.label.as_ref().and_then(|l| l.profitable_trade))
        .collect();
    let net_return: StringArray = records
        .iter()
        .map(|r| {
            r.label
                .as_ref()
                .and_then(|l| l.net_return)
                .map(|v| v.normalize().to_string())
        })
        .collect();
    let forward_return_n_candles: StringArray = records
        .iter()
        .map(|r| {
            r.label
                .as_ref()
                .and_then(|l| l.forward_return_n_candles)
                .map(|v| v.normalize().to_string())
        })
        .collect();

    RecordBatch::try_new(
        schema(),
        vec![
            Arc::new(record_id),
            Arc::new(decision_id),
            Arc::new(symbol),
            Arc::new(timeframe),
            Arc::new(observation_timestamp),
            Arc::new(action),
            Arc::new(strategy_name),
            Arc::new(strategy_version),
            Arc::new(raw_confidence),
            Arc::new(adjusted_confidence),
            Arc::new(feature_set_id),
            Arc::new(feature_schema_version),
            Arc::new(features_json),
            Arc::new(order_created),
            Arc::new(executed),
            Arc::new(entry_price),
            Arc::new(exit_price),
            Arc::new(quantity),
            Arc::new(fees),
            Arc::new(slippage),
            Arc::new(pnl),
            Arc::new(exit_reason),
            Arc::new(label_version),
            Arc::new(profitable_trade),
            Arc::new(net_return),
            Arc::new(forward_return_n_candles),
        ],
    )
}

/// Writes `records` to a single Parquet file at `path`, ZSTD-compressed.
/// Returns the number of bytes written (via the file's size after
/// closing the writer, since `ArrowWriter` doesn't report it directly).
pub fn write_parquet_file(
    path: &Path,
    records: &[TrainingRecord],
) -> Result<u64, parquet::errors::ParquetError> {
    let batch = records_to_batch(records)?;
    let file = File::create(path)?;
    let props = WriterProperties::builder()
        .set_compression(Compression::ZSTD(Default::default()))
        .build();
    let mut writer = ArrowWriter::try_new(file, schema(), Some(props))?;
    writer.write(&batch)?;
    writer.close()?;
    Ok(std::fs::metadata(path).map(|m| m.len()).unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;

    use super::*;
    use crate::domain::dataset::OutcomeLabel;
    use crate::domain::decision::{DecisionContext, DecisionOutcome, QuantitativeDecision};
    use crate::domain::feature::{Feature, FeatureName, FeatureSet, FeatureVersion};
    use crate::domain::market::{MarketDataQualityReport, MarketRegime, Symbol, Timeframe};
    use crate::domain::shared::{Id, Percentage, Timestamp};
    use crate::domain::signal::{Confidence, SignalAction};
    use crate::domain::strategy::{StrategyName, StrategyVersion};
    use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;

    fn sample_record() -> TrainingRecord {
        let feature_set = FeatureSet {
            feature_set_id: Id::generate(),
            schema_version: FeatureVersion::new("v1").unwrap(),
            symbol: Symbol::new("BTCUSDT").unwrap(),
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
            symbol: Symbol::new("BTCUSDT").unwrap(),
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
            label: Some(OutcomeLabel {
                label_version: crate::domain::dataset::LabelVersion::new("v1").unwrap(),
                take_profit_before_stop: Some(true),
                stop_before_take_profit: Some(false),
                forward_return_n_candles: Some(dec!(0.02)),
                max_favorable_excursion: Some(dec!(0.03)),
                max_adverse_excursion: Some(dec!(0.01)),
                net_return: Some(dec!(0.02)),
                profitable_trade: Some(true),
                future_regime: Some(MarketRegime::TrendingUp),
                future_volatility: Some(dec!(0.01)),
                observed_slippage: None,
            }),
        }
    }

    #[test]
    fn writes_a_readable_parquet_file_with_the_expected_row_count() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("part-00000.parquet");
        let records = vec![sample_record(), sample_record()];

        let bytes_written = write_parquet_file(&path, &records).unwrap();
        assert!(bytes_written > 0);

        let file = File::open(&path).unwrap();
        let reader = ParquetRecordBatchReaderBuilder::try_new(file)
            .unwrap()
            .build()
            .unwrap();
        let total_rows: usize = reader.map(|batch| batch.unwrap().num_rows()).sum();
        assert_eq!(total_rows, 2);
    }
}
