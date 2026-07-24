//! The only place an `ApplicationError` (or a `GrpcMappingError` from
//! this module's sibling `mapper`) turns into a `tonic::Status`. Nothing
//! upstream of here inspects an `ApplicationError` variant to decide
//! transport-level behavior.

use tonic::Status;

use crate::application::ApplicationError;
use crate::application::ports::output::RepositoryError;

use super::mapper::GrpcMappingError;

pub fn application_error_to_status(err: ApplicationError) -> Status {
    let message = err.to_string();
    match err {
        ApplicationError::NotFound(_) => Status::not_found(message),
        // `RepositoryError::NotFound` specifically means "the client
        // asked for an id that doesn't exist" (e.g.
        // `RegisterDecisionOutcome` for a `decision_id` that was never
        // created) — that's a client-facing 404, not a server fault, and
        // must not fall into the catch-all `Unavailable`/
        // `OperationFailed` -> `Internal` mapping below.
        ApplicationError::Repository(RepositoryError::NotFound) => Status::not_found(message),
        ApplicationError::Validation(_) => Status::invalid_argument(message),
        ApplicationError::IdempotencyConflict(_) => Status::already_exists(message),
        ApplicationError::ResourceExhausted(_) => Status::resource_exhausted(message),
        ApplicationError::ModelInference(_) | ApplicationError::ModelRegistry(_) => {
            Status::unavailable(message)
        }
        ApplicationError::Repository(_)
        | ApplicationError::EventBus(_)
        | ApplicationError::Executor(_)
        | ApplicationError::DatasetSink(_)
        | ApplicationError::ObjectStorage(_) => Status::internal(message),
        ApplicationError::Domain(_)
        | ApplicationError::Mapping(_)
        | ApplicationError::Backtest(_)
        | ApplicationError::Strategy(_)
        | ApplicationError::StrategyRegistry(_)
        | ApplicationError::Signal(_)
        | ApplicationError::Feature(_)
        | ApplicationError::Label(_)
        | ApplicationError::RegimeDetection(_)
        | ApplicationError::SearchSpace(_) => Status::invalid_argument(message),
    }
}

pub fn grpc_mapping_error_to_status(err: GrpcMappingError) -> Status {
    Status::invalid_argument(err.to_string())
}
