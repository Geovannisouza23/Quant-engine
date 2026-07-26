//! Builds every concrete `infrastructure` adapter from `Settings`.
//! Nothing outside `src/app` constructs one of these directly —
//! `application`/`interfaces` only ever see them behind the `Arc<dyn
//! Port>` trait objects returned here. Each `build_*` function owns the
//! "what do we do if this dependency is unavailable at startup"
//! decision for its own piece (documented per function); nothing here
//! decides whether the *process* should abort — that's `application.rs`,
//! which is the only place a `ProviderError` can turn into an early exit.

use std::sync::Arc;
use std::time::Duration;

use sqlx::postgres::PgPoolOptions;
use thiserror::Error;

use crate::application::ports::output::ModelInferenceError;
use crate::application::ports::output::{
    BacktestRepository, CandleHistory, Clock, DatasetSink, DecisionRepository, EventBus,
    FeatureRepository, IdentifierGenerator, ModelInference, ModelRegistry, OptimizationRepository,
    ResourceScheduler,
};
use crate::config::{InferenceProvider, Settings};
use crate::domain::feature::FeatureSet;
use crate::domain::feature::FeatureVersion;
use crate::domain::prediction::{
    ModelMetadata, ModelName, ModelPrediction, ModelStage, ModelVersion,
};
use crate::infrastructure::cache::RedisDedupStore;
use crate::infrastructure::clock::system_clock::SystemClock;
use crate::infrastructure::dataset::LocalDatasetSink;
use crate::infrastructure::execution::{SemaphoreResourceScheduler, TokioTaskExecutor};
use crate::infrastructure::identifier::uuid_generator::UuidGenerator;
use crate::infrastructure::messaging::memory::event_bus::MemoryEventBus;
use crate::infrastructure::messaging::nats::{self, NatsEventBus};
use crate::infrastructure::model::registry::LocalFilesystemModelRegistry;
use crate::infrastructure::model::{
    DisabledModel, InMemoryTestModel, ModelLoader, RemoteGrpcModel,
};
use crate::infrastructure::repository::memory::{
    InMemoryBacktestRepository, InMemoryCandleHistory, InMemoryDecisionRepository,
    InMemoryFeatureRepository,
};
use crate::infrastructure::repository::postgres::PostgresBacktestRepository;

#[derive(Debug, Error)]
pub enum ProviderError {
    #[error("failed to connect to the required NATS server at {url}: {source}")]
    Nats {
        url: String,
        source: nats::NatsClientError,
    },
    #[error("failed to connect to the required Redis server at {url}: {source}")]
    Redis {
        url: String,
        source: crate::infrastructure::cache::RedisDedupError,
    },
    #[error("timed out after {waited_secs}s connecting to the required NATS server at {url}")]
    NatsConnectTimeout { url: String, waited_secs: u64 },
    #[error("failed to provision the required JetStream stream: {0}")]
    JetStream(#[from] nats::JetStreamError),
    #[error("failed to connect to the required Postgres database: {0}")]
    Postgres(#[from] sqlx::Error),
    #[error("failed to run database migrations: {0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),
    #[error("failed to build the feature schema registry: {0}")]
    FeatureSchema(String),
    #[error("failed to connect to the configured remote inference gRPC endpoint: {0}")]
    RemoteInference(ModelInferenceError),
}

pub fn build_clock() -> Arc<dyn Clock> {
    Arc::new(SystemClock)
}

pub fn build_identifier_generator() -> Arc<dyn IdentifierGenerator> {
    Arc::new(UuidGenerator)
}

pub fn build_task_executor() -> Arc<TokioTaskExecutor> {
    Arc::new(TokioTaskExecutor)
}

pub fn build_resource_scheduler(settings: &Settings) -> Arc<dyn ResourceScheduler> {
    let cfg = &settings.resources;
    let permits = if cfg.heavy_job_mutual_exclusion {
        1
    } else {
        cfg.max_concurrent_backtests
            .max(cfg.max_concurrent_feature_jobs)
            .max(cfg.max_concurrent_optimizations)
            .max(1)
    };
    Arc::new(SemaphoreResourceScheduler::new(
        permits,
        cfg.queue_depth_max,
        Duration::from_secs(cfg.admission_timeout_secs),
    ))
}

/// A reachable NATS server is preferred but never mandatory unless
/// `settings.nats.required` says otherwise: on failure, this falls back
/// to an in-process `MemoryEventBus` and logs a warning rather than
/// propagating an error, *except* when `required` is `true`, in which
/// case the caller gets the error and (per `application.rs`) startup
/// aborts. Either way `EvaluateSignal` and friends keep working — event
/// publishing is always best-effort from a use case's point of view.
/// Second element is `Some` only when NATS is actually connected — used
/// by `application.rs` to decide whether the two real NATS consumers
/// (`decision_outcome_received`/`model_approved`) have anything to bind
/// a `PullConsumer` to. Never `Some` when the fallback `MemoryEventBus`
/// is in play, even if `nats.required` is `true` (that combination
/// instead surfaces as an `Err` — see below).
pub async fn build_event_bus(
    settings: &Settings,
) -> Result<(Arc<dyn EventBus>, Option<async_nats::jetstream::Context>), ProviderError> {
    let cfg = &settings.nats;
    match try_build_nats_event_bus(settings).await {
        Ok((bus, context)) => Ok((Arc::new(bus), Some(context))),
        Err(err) if cfg.required => Err(err),
        Err(err) => {
            tracing::warn!(error = %err, url = %cfg.url, "NATS unavailable at startup; falling back to the in-memory event bus (events will not leave this process)");
            Ok((Arc::new(MemoryEventBus::new(4096)), None))
        }
    }
}

/// Mirrors `build_event_bus`'s optionality: a reachable Redis is
/// preferred but never mandatory unless `settings.redis.required` says
/// otherwise. `None` means "no Redis" — the `Inbox` falls back to its
/// pre-existing `moka`-only dedup, exactly as it behaved before this
/// was added.
pub async fn build_redis_dedup_store(
    settings: &Settings,
) -> Result<Option<RedisDedupStore>, ProviderError> {
    let cfg = &settings.redis;
    match RedisDedupStore::connect(&cfg.url).await {
        Ok(store) => Ok(Some(store)),
        Err(err) if cfg.required => Err(ProviderError::Redis {
            url: cfg.url.clone(),
            source: err,
        }),
        Err(err) => {
            tracing::warn!(error = %err, url = %cfg.url, "redis unavailable at startup; the NATS Inbox falls back to per-process moka dedup only");
            Ok(None)
        }
    }
}

async fn try_build_nats_event_bus(
    settings: &Settings,
) -> Result<(NatsEventBus, async_nats::jetstream::Context), ProviderError> {
    let cfg = &settings.nats;
    let connect_timeout = Duration::from_secs(cfg.connect_timeout_secs);
    let client = tokio::time::timeout(connect_timeout, nats::connect(&cfg.url))
        .await
        .map_err(|_| ProviderError::NatsConnectTimeout {
            url: cfg.url.clone(),
            waited_secs: cfg.connect_timeout_secs,
        })?
        .map_err(|source| ProviderError::Nats {
            url: cfg.url.clone(),
            source,
        })?;
    let context = async_nats::jetstream::new(client);
    nats::get_or_create_stream(&context, &cfg.stream_prefix).await?;
    Ok((
        NatsEventBus::new(context.clone(), cfg.stream_prefix.clone()),
        context,
    ))
}

/// `BacktestRepository`/`OptimizationRepository` are always implemented
/// by the same adapter (in-memory or Postgres) — cloning the concrete
/// `Arc` twice and coercing each clone to its own trait object is the
/// standard way to hand out two differently-typed handles to one shared
/// instance.
pub async fn build_backtest_repositories(
    settings: &Settings,
) -> Result<(Arc<dyn BacktestRepository>, Arc<dyn OptimizationRepository>), ProviderError> {
    if !settings.database.required {
        let repo = Arc::new(InMemoryBacktestRepository::new());
        let backtests: Arc<dyn BacktestRepository> = repo.clone();
        let optimizations: Arc<dyn OptimizationRepository> = repo;
        return Ok((backtests, optimizations));
    }

    let pool = PgPoolOptions::new()
        .max_connections(settings.database.max_connections)
        .acquire_timeout(Duration::from_secs(settings.database.connect_timeout_secs))
        .connect(&settings.database.url)
        .await?;
    sqlx::migrate!("./migrations").run(&pool).await?;

    let repo = Arc::new(PostgresBacktestRepository::new(pool));
    let backtests: Arc<dyn BacktestRepository> = repo.clone();
    let optimizations: Arc<dyn OptimizationRepository> = repo;
    Ok((backtests, optimizations))
}

/// Always in-memory — there is no Postgres adapter for the
/// `TrainingRecord` tree yet (a known, documented gap: outcomes
/// registered via `RegisterDecisionOutcome` do not currently survive a
/// process restart). Tracked in `docs/decisions`; not fixed here.
pub fn build_decision_repository() -> Arc<dyn DecisionRepository> {
    Arc::new(InMemoryDecisionRepository::new())
}

/// Always in-memory, same as `build_decision_repository` — see
/// `CandleHistory`'s own doc comment for why that's by design here,
/// not a gap.
pub fn build_candle_history(settings: &Settings) -> Arc<dyn CandleHistory> {
    Arc::new(InMemoryCandleHistory::new(
        settings.label.candle_history_capacity,
    ))
}

pub fn build_feature_repository() -> Arc<dyn FeatureRepository> {
    Arc::new(InMemoryFeatureRepository::new())
}

/// Independent of `inference.provider`: `GetModelMetadata`/
/// `ReloadApprovedModel` read the registry regardless of whether a
/// model is actively loaded for inference.
pub fn build_model_registry(settings: &Settings) -> Arc<dyn ModelRegistry> {
    Arc::new(LocalFilesystemModelRegistry::new(
        settings.inference.model_registry_root.clone(),
    ))
}

pub fn build_dataset_sink(settings: &Settings) -> Arc<dyn DatasetSink> {
    Arc::new(LocalDatasetSink::new(
        settings.dataset.export_root_dir.clone(),
        settings.dataset.max_bytes_per_file,
        settings.dataset.max_rows_per_file,
    ))
}

fn build_model_metadata_from_config(settings: &Settings) -> Result<ModelMetadata, ProviderError> {
    let stage = match settings.inference.default_model_stage.as_str() {
        "APPROVED" => ModelStage::Approved,
        "CANARY" => ModelStage::Canary,
        _ => ModelStage::Production,
    };
    Ok(ModelMetadata {
        name: ModelName::new(&settings.inference.default_model_name)
            .map_err(|e| ProviderError::FeatureSchema(e.to_string()))?,
        version: ModelVersion::new(&settings.inference.default_model_version)
            .map_err(|e| ProviderError::FeatureSchema(e.to_string()))?,
        stage,
        feature_schema_version: FeatureVersion::new(&settings.feature.schema_version)
            .map_err(|e| ProviderError::FeatureSchema(e.to_string()))?,
        artifact_sha256: "remote-served".to_string(),
        retired: false,
    })
}

/// Bridges the atomically-hot-swappable `ModelLoader` (which is *not*
/// itself a `ModelInference`, it's the load/verify/warm-up orchestrator)
/// to the `ModelInference` port every use case actually calls through.
struct LoaderBackedModel<R: ModelRegistry + Send + Sync + 'static> {
    loader: Arc<ModelLoader<R>>,
}

impl<R: ModelRegistry + Send + Sync + 'static> ModelInference for LoaderBackedModel<R> {
    fn metadata(&self) -> Result<ModelMetadata, ModelInferenceError> {
        self.loader
            .current()
            .ok_or(ModelInferenceError::Disabled)?
            .metadata()
    }

    fn predict(&self, features: &FeatureSet) -> Result<ModelPrediction, ModelInferenceError> {
        self.loader
            .current()
            .ok_or(ModelInferenceError::Disabled)?
            .predict(features)
    }
}

/// `Disabled` is the only provider that can never fail to construct —
/// deliberately the fallback for `Onnx`/`RemoteGrpc` misconfiguration or
/// unavailability at startup (per `InferenceFailurePolicy::
/// FailOpenToDeterministic`, the crate's default): a model that can't be
/// loaded degrades to "no model in the loop", not a boot failure.
pub async fn build_model_inference(
    settings: &Settings,
) -> Result<Arc<dyn ModelInference>, ProviderError> {
    match settings.inference.provider {
        InferenceProvider::Disabled => Ok(Arc::new(DisabledModel)),
        InferenceProvider::Mock => {
            let schema_version = FeatureVersion::new(&settings.feature.schema_version)
                .map_err(|e| ProviderError::FeatureSchema(e.to_string()))?;
            match InMemoryTestModel::new(
                &settings.inference.default_model_name,
                &settings.inference.default_model_version,
                schema_version,
            ) {
                Ok(model) => Ok(Arc::new(model)),
                Err(err) => {
                    tracing::warn!(error = %err, "failed to build the mock inference model; falling back to disabled");
                    Ok(Arc::new(DisabledModel))
                }
            }
        }
        InferenceProvider::Onnx => {
            let registry =
                LocalFilesystemModelRegistry::new(settings.inference.model_registry_root.clone());
            let schema_version = FeatureVersion::new(&settings.feature.schema_version)
                .map_err(|e| ProviderError::FeatureSchema(e.to_string()))?;
            let feature_schemas = Arc::new(crate::domain::feature::FeatureSchemaRegistry::new(
                schema_version.clone(),
                vec![crate::domain::feature::FeatureSchemaSet::v1(schema_version)],
            ));
            let loader = Arc::new(ModelLoader::new(
                registry,
                feature_schemas,
                settings.inference.model_max_artifact_size_bytes,
                settings.inference.warmup_iterations,
            ));
            let stage = match settings.inference.default_model_stage.as_str() {
                "APPROVED" => ModelStage::Approved,
                "CANARY" => ModelStage::Canary,
                _ => ModelStage::Production,
            };
            if let Err(err) = loader.load(&settings.inference.default_model_name, stage) {
                tracing::warn!(error = %err, model = %settings.inference.default_model_name, "failed to load the configured ONNX model at startup; serving with no model until a successful ReloadApprovedModel");
            }
            Ok(Arc::new(LoaderBackedModel { loader }))
        }
        InferenceProvider::RemoteGrpc => {
            let Some(endpoint) = settings.inference.remote_grpc_endpoint.clone() else {
                tracing::warn!(
                    "inference.provider is remote_grpc but no remote_grpc_endpoint is configured; falling back to disabled"
                );
                return Ok(Arc::new(DisabledModel));
            };
            let metadata = build_model_metadata_from_config(settings)?;
            match RemoteGrpcModel::connect(&endpoint, metadata).await {
                Ok(model) => Ok(Arc::new(model)),
                Err(err) => {
                    tracing::warn!(error = %err, %endpoint, "failed to connect to the remote inference endpoint at startup; falling back to disabled");
                    Ok(Arc::new(DisabledModel))
                }
            }
        }
    }
}
