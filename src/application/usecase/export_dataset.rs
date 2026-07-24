use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use sha2::{Digest, Sha256};

use crate::application::ApplicationError;
use crate::application::dto::{ExportDatasetRequestDto, ExportDatasetResponseDto};
use crate::application::ports::input::ExportDatasetPort;
use crate::application::ports::output::{
    Clock, DatasetExportMetadata, DatasetSink, DecisionRepository, EventBus, IdentifierGenerator,
    JobKind, ResourceScheduler,
};
use crate::contracts::events::EventEnvelope;
use crate::contracts::events::v1::{
    DatasetExportCompleted, DatasetExportFailed, DatasetExportRequested,
};
use crate::domain::dataset::{DataPartition, DatasetName, DatasetVersion, TrainingRecord};
use crate::domain::market::{Symbol, Timeframe};
use crate::domain::shared::{DatasetExportId, Id, Timestamp};

pub struct ExportDatasetUseCase {
    decisions: Arc<dyn DecisionRepository>,
    dataset_sink: Arc<dyn DatasetSink>,
    resource_scheduler: Arc<dyn ResourceScheduler>,
    event_bus: Arc<dyn EventBus>,
    clock: Arc<dyn Clock>,
    identifiers: Arc<dyn IdentifierGenerator>,
    engine_version: String,
}

impl ExportDatasetUseCase {
    pub fn new(
        decisions: Arc<dyn DecisionRepository>,
        dataset_sink: Arc<dyn DatasetSink>,
        resource_scheduler: Arc<dyn ResourceScheduler>,
        event_bus: Arc<dyn EventBus>,
        clock: Arc<dyn Clock>,
        identifiers: Arc<dyn IdentifierGenerator>,
        engine_version: impl Into<String>,
    ) -> Self {
        Self {
            decisions,
            dataset_sink,
            resource_scheduler,
            event_bus,
            clock,
            identifiers,
            engine_version: engine_version.into(),
        }
    }
}

fn partition_records(
    records: Vec<TrainingRecord>,
    dataset_name: &DatasetName,
    dataset_version: &DatasetVersion,
) -> HashMap<(String, String, u16, u8, u8), Vec<TrainingRecord>> {
    use chrono::Datelike;
    let mut partitions: HashMap<(String, String, u16, u8, u8), Vec<TrainingRecord>> =
        HashMap::new();
    for record in records {
        let observed = record.observation_timestamp.value();
        let key = (
            record.symbol.to_string(),
            record.timeframe.to_string(),
            observed.year() as u16,
            observed.month() as u8,
            observed.day() as u8,
        );
        partitions.entry(key).or_default().push(record);
    }
    let _ = (dataset_name, dataset_version);
    partitions
}

#[async_trait]
impl ExportDatasetPort for ExportDatasetUseCase {
    async fn execute(
        &self,
        request: ExportDatasetRequestDto,
    ) -> Result<ExportDatasetResponseDto, ApplicationError> {
        let dataset_name = DatasetName::new(&request.dataset_name)?;
        let dataset_version = DatasetVersion::new(&request.dataset_version)?;
        let symbols = request
            .symbols
            .iter()
            .map(Symbol::new)
            .collect::<Result<Vec<_>, _>>()?;
        let timeframes = request
            .timeframes
            .iter()
            .map(|t| Timeframe::parse(t))
            .collect::<Result<Vec<_>, _>>()?;

        let export_id: DatasetExportId = Id::new(self.identifiers.new_id())?;
        let now = self.clock.now();

        let requested_event = EventEnvelope::new(
            "DatasetExportRequested",
            1,
            export_id.to_string(),
            "dataset_export",
            1,
            format!("{export_id}-requested-1"),
            now.value(),
            serde_json::to_value(DatasetExportRequested {
                export_id: export_id.to_string(),
                dataset_name: request.dataset_name.clone(),
                dataset_version: request.dataset_version.clone(),
            })
            .unwrap_or(serde_json::Value::Null),
        );
        let _ = self.event_bus.publish(requested_event).await;

        let _permit = self
            .resource_scheduler
            .acquire(JobKind::FeatureBatch)
            .await?;

        let mut all_records = Vec::new();
        for symbol in &symbols {
            for &timeframe in &timeframes {
                let found = self
                    .decisions
                    .find_in_range(
                        symbol,
                        timeframe,
                        Timestamp::new(request.start_at),
                        Timestamp::new(request.end_at),
                    )
                    .await?;
                all_records.extend(found);
            }
        }
        let record_count = all_records.len() as u64;
        let partitions = partition_records(all_records, &dataset_name, &dataset_version);

        let mut hasher = Sha256::new();
        hasher.update(request.dataset_name.as_bytes());
        hasher.update(request.dataset_version.as_bytes());
        hasher.update(record_count.to_le_bytes());
        let hash = format!("{:x}", hasher.finalize());

        let mut export_error = None;
        for ((symbol, timeframe, year, month, day), records) in &partitions {
            let partition = DataPartition {
                dataset_name: dataset_name.clone(),
                dataset_version: dataset_version.clone(),
                symbol: Symbol::new(symbol)?,
                timeframe: Timeframe::parse(timeframe)?,
                year: *year,
                month: *month,
                day: *day,
            };
            if let Err(err) = self.dataset_sink.write_partition(&partition, records).await {
                export_error = Some(err.to_string());
                break;
            }
        }

        let completed_at = self.clock.now();
        if export_error.is_none() {
            let metadata = DatasetExportMetadata {
                dataset_name: dataset_name.clone(),
                dataset_version: dataset_version.clone(),
                schema_version: "v1".to_string(),
                feature_version: "v1".to_string(),
                label_version: request.label_version.clone(),
                symbols: request.symbols.clone(),
                timeframes: request.timeframes.clone(),
                record_count,
                hash: hash.clone(),
                created_at: completed_at,
                engine_version: self.engine_version.clone(),
            };
            if let Err(err) = self.dataset_sink.finalize(&metadata).await {
                export_error = Some(err.to_string());
            }
        }

        let status = if let Some(reason) = export_error {
            let event = EventEnvelope::new(
                "DatasetExportFailed",
                1,
                export_id.to_string(),
                "dataset_export",
                2,
                format!("{export_id}-failed-2"),
                completed_at.value(),
                serde_json::to_value(DatasetExportFailed {
                    export_id: export_id.to_string(),
                    reason,
                })
                .unwrap_or(serde_json::Value::Null),
            );
            let _ = self.event_bus.publish(event).await;
            "FAILED"
        } else {
            let event = EventEnvelope::new(
                "DatasetExportCompleted",
                1,
                export_id.to_string(),
                "dataset_export",
                2,
                format!("{export_id}-completed-2"),
                completed_at.value(),
                serde_json::to_value(DatasetExportCompleted {
                    export_id: export_id.to_string(),
                    record_count,
                    dataset_hash: hash,
                })
                .unwrap_or(serde_json::Value::Null),
            );
            let _ = self.event_bus.publish(event).await;
            "COMPLETED"
        };

        Ok(ExportDatasetResponseDto {
            export_id: export_id.to_string(),
            status: status.to_string(),
        })
    }
}
