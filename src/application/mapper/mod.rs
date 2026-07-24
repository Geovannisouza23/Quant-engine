//! Explicit, mechanical conversions between wire/DTO shapes and domain
//! types — `protobuf <-> application::dto <-> domain`. Every mapper
//! function here is a pure, no-I/O transformation; business logic never
//! lives in a mapper.

pub mod backtest_mapper;
pub mod decision_mapper;
pub mod feature_mapper;
pub mod market_mapper;
pub mod prediction_mapper;
pub mod signal_mapper;

use thiserror::Error;

use crate::domain::shared::DomainError;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum MappingError {
    #[error("missing required field: {0}")]
    MissingField(&'static str),
    #[error(transparent)]
    Domain(#[from] DomainError),
    #[error("invalid value '{value}' for field {field}")]
    InvalidEnumValue { field: &'static str, value: String },
}
