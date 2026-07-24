use crate::application::dto::EvaluateSignalRequestDto;

/// The `EvaluateSignal` command is exactly the request DTO — kept as a
/// type alias rather than a duplicate struct, since the DTO is already a
/// plain, transport-agnostic data shape with no behavior attached.
pub type EvaluateSignalCommand = EvaluateSignalRequestDto;
