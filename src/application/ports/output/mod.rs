pub mod backtest_repository;
pub mod candle_history;
pub mod clock;
pub mod dataset_sink;
pub mod decision_repository;
pub mod event_bus;
pub mod feature_repository;
pub mod identifier_generator;
pub mod model_inference;
pub mod model_registry;
pub mod object_storage;
pub mod resource_scheduler;
pub mod task_executor;

use thiserror::Error;

/// Shared across every repository-shaped output port
/// (`BacktestRepository`, `OptimizationRepository`, `DecisionRepository`,
/// `FeatureRepository`) — the storage backends are structurally
/// interchangeable failure modes (not found / backend unavailable /
/// operation failed), so one error type serves all of them rather than
/// four near-identical enums.
#[derive(Debug, Error)]
pub enum RepositoryError {
    #[error("not found")]
    NotFound,
    #[error("repository backend unavailable: {0}")]
    Unavailable(String),
    #[error("repository operation failed: {0}")]
    OperationFailed(String),
}

pub use backtest_repository::{
    BacktestRecord, BacktestRepository, JobStatus, OptimizationRecord, OptimizationRepository,
};
pub use candle_history::CandleHistory;
pub use clock::Clock;
pub use dataset_sink::{DatasetExportMetadata, DatasetSink, DatasetSinkError, DatasetWriteReport};
pub use decision_repository::DecisionRepository;
pub use event_bus::{EventBus, EventBusError};
pub use feature_repository::FeatureRepository;
pub use identifier_generator::IdentifierGenerator;
pub use model_inference::{ModelInference, ModelInferenceError};
pub use model_registry::{ModelRegistry, ModelRegistryError};
pub use object_storage::{ObjectStorage, ObjectStorageError};
pub use resource_scheduler::{
    JobKind, ResourceExhaustedError, ResourcePermit, ResourceScheduler, ResourceSnapshot,
};
pub use task_executor::{ExecutorError, TaskExecutor};
