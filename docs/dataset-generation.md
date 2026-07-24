# Dataset Generation

`ExportDataset` writes `TrainingRecord`s (built at decision time by
`EvaluateSignal`, updated by `RegisterDecisionOutcome`/label
computation) to partitioned Parquet files via the `DatasetSink` port
(`application::ports::output::dataset_sink`).

## Partition layout

`domain::dataset::DataPartition::to_path_segments()` (pure, no I/O):

```
{dataset_name}/{dataset_version}/symbol={symbol}/timeframe={timeframe}/year={yyyy}/month={mm}/day={dd}/
```

`infrastructure::dataset::partitioner::partition_path` turns this into
an actual filesystem path under `dataset.export_root_dir`, through the
same `safe_join` path-traversal guard every filesystem-touching adapter
in this crate uses.

## Files

- `part-NNNNN.parquet` — one or more per partition, rolling to a new
  file once `dataset.max_rows_per_file` is exceeded (`max_bytes_per_file`
  is checked after the fact and only logged, not enforced, since a
  chunk's encoded size isn't known until after writing it).
- `manifest.json` — written once, after every partition for the export
  has succeeded, containing `dataset_name`, `dataset_version`,
  `schema_version`, `feature_version`, `label_version`, `symbols`,
  `timeframes`, `record_count`, `hash`, `created_at`, `engine_version`.
- `_SUCCESS` — an empty marker file, written last (after `manifest.json`,
  via write-to-temp-then-rename for both files). A reader globbing for
  `_SUCCESS` is guaranteed every partition file and the manifest already
  landed — it never observes a half-written export.

## Parquet schema

`infrastructure::dataset::parquet_sink::schema()` — a flat, 26-column
schema. Core decision/outcome/label fields each get their own typed
column (what a training pipeline actually filters/joins on); the full
feature map is a single JSON-string column (`features_json`) rather than
one column per `FeatureName`, to avoid a 34-column-wide,
schema-version-coupled table for a value most consumers parse into a
dict/DataFrame row anyway. Money/decimal values are `Utf8` (string)
columns, not a native Arrow decimal type — kept as strings for
simplicity and consistency with the "decimal-as-string" convention used
everywhere else in this crate's wire formats.

ZSTD compression (`parquet::basic::Compression::ZSTD`).

## What's not yet wired

- `TrainingRecord.label` (leakage-safe label generation via
  `domain::services::label_calculator`) is computed and tested in
  isolation but no use case currently populates it before export —
  `ExportDatasetUseCase` exports whatever `label` value is already on
  the stored `TrainingRecord`, which is `None` for every record written
  today (`EvaluateMarketSignalUseCase` always stores `label: None`).
- `DecisionRepository::find_in_range` (what `ExportDatasetUseCase` reads
  from) is backed by `InMemoryDecisionRepository` only — an export only
  ever sees records created since the current process started. See
  `docs/decisions/0005-postgres-required-for-outcomes.md`.
