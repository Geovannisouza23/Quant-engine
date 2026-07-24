//! Use cases, commands/queries, DTOs, ports, and mappers — orchestration
//! that depends on `domain` but never on a concrete `infrastructure`
//! adapter (only on the trait-shaped output ports in
//! `application::ports::output`).

pub mod command;
pub mod dto;
pub mod mapper;
pub mod ports;
pub mod query;
pub mod usecase;

use thiserror::Error;

use crate::domain::backtest::BacktestError;
use crate::domain::feature::FeatureError;
use crate::domain::optimizer::SearchSpaceError;
use crate::domain::services::{LabelError, RegimeDetectionError};
use crate::domain::shared::DomainError;
use crate::domain::signal::SignalError;
use crate::domain::strategy::{StrategyError, StrategyRegistryError};

use mapper::MappingError;
use ports::output::{
    DatasetSinkError, EventBusError, ExecutorError, ModelInferenceError, ModelRegistryError,
    ObjectStorageError, RepositoryError, ResourceExhaustedError,
};

/// The application layer's own aggregate error — everything a use case
/// can fail with, in one type. `interfaces::grpc::error_mapper` is the
/// only place this gets turned into a `tonic::Status`; nothing upstream
/// of that ever inspects an `ApplicationError` variant to decide
/// business behavior (that would be a layering violation right back
/// into the interfaces layer).
#[derive(Debug, Error)]
pub enum ApplicationError {
    #[error(transparent)]
    Domain(#[from] DomainError),
    #[error(transparent)]
    Mapping(#[from] MappingError),
    #[error(transparent)]
    Repository(#[from] RepositoryError),
    #[error(transparent)]
    EventBus(#[from] EventBusError),
    #[error(transparent)]
    Executor(#[from] ExecutorError),
    #[error(transparent)]
    ResourceExhausted(#[from] ResourceExhaustedError),
    #[error(transparent)]
    ModelInference(#[from] ModelInferenceError),
    #[error(transparent)]
    ModelRegistry(#[from] ModelRegistryError),
    #[error(transparent)]
    DatasetSink(#[from] DatasetSinkError),
    #[error(transparent)]
    ObjectStorage(#[from] ObjectStorageError),
    #[error(transparent)]
    Backtest(#[from] BacktestError),
    #[error(transparent)]
    Strategy(#[from] StrategyError),
    #[error(transparent)]
    StrategyRegistry(#[from] StrategyRegistryError),
    #[error(transparent)]
    Signal(#[from] SignalError),
    #[error(transparent)]
    Feature(#[from] FeatureError),
    #[error(transparent)]
    Label(#[from] LabelError),
    #[error(transparent)]
    RegimeDetection(#[from] RegimeDetectionError),
    #[error(transparent)]
    SearchSpace(#[from] SearchSpaceError),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("validation failed: {0}")]
    Validation(String),
    #[error("idempotency conflict: request '{0}' was already seen with a different payload")]
    IdempotencyConflict(String),
}
