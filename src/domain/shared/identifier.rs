use std::fmt;
use std::marker::PhantomData;
use std::str::FromStr;

use uuid::Uuid;

use super::error::DomainError;

/// A type-tagged UUID. `Id<SignalMarker>` and `Id<RequestMarker>` are
/// distinct types at compile time even though both wrap a `Uuid` —
/// prevents accidentally passing a request id where a signal id is
/// expected. One generic type covers every "*ID" Value Object in the
/// spec (SignalID, RequestID, CorrelationID, DecisionID, BacktestID,
/// CausationID, ...) without near-duplicate newtypes.
pub struct Id<Kind> {
    value: Uuid,
    _kind: PhantomData<fn() -> Kind>,
}

impl<Kind> Id<Kind> {
    pub fn new(value: Uuid) -> Result<Self, DomainError> {
        if value.is_nil() {
            return Err(DomainError::InvalidIdentifier);
        }
        Ok(Self {
            value,
            _kind: PhantomData,
        })
    }

    pub fn generate() -> Self {
        Self {
            value: Uuid::new_v4(),
            _kind: PhantomData,
        }
    }

    pub fn value(&self) -> Uuid {
        self.value
    }
}

impl<Kind> Clone for Id<Kind> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<Kind> Copy for Id<Kind> {}
impl<Kind> PartialEq for Id<Kind> {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}
impl<Kind> Eq for Id<Kind> {}
impl<Kind> std::hash::Hash for Id<Kind> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.value.hash(state);
    }
}
impl<Kind> fmt::Debug for Id<Kind> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Id({})", self.value)
    }
}
impl<Kind> fmt::Display for Id<Kind> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.value)
    }
}
impl<Kind> FromStr for Id<Kind> {
    type Err = DomainError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let uuid = Uuid::parse_str(s).map_err(|_| DomainError::InvalidIdentifier)?;
        Self::new(uuid)
    }
}

pub struct SignalMarker;
pub struct RequestMarker;
pub struct CorrelationMarker;
pub struct DecisionMarker;
pub struct BacktestMarker;
pub struct OptimizationMarker;
pub struct CausationMarker;
pub struct FeatureSetMarker;
pub struct TrainingRecordMarker;
pub struct DatasetExportMarker;

pub type SignalId = Id<SignalMarker>;
pub type RequestId = Id<RequestMarker>;
pub type CorrelationId = Id<CorrelationMarker>;
pub type DecisionId = Id<DecisionMarker>;
pub type BacktestId = Id<BacktestMarker>;
pub type OptimizationId = Id<OptimizationMarker>;
pub type CausationId = Id<CausationMarker>;
pub type FeatureSetId = Id<FeatureSetMarker>;
pub type TrainingRecordId = Id<TrainingRecordMarker>;
pub type DatasetExportId = Id<DatasetExportMarker>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generate_produces_non_nil_id() {
        let id: SignalId = Id::generate();
        assert!(!id.value().is_nil());
    }

    #[test]
    fn rejects_nil_uuid() {
        assert!(SignalId::new(Uuid::nil()).is_err());
    }

    #[test]
    fn round_trips_through_display_and_from_str() {
        let id: RequestId = Id::generate();
        let parsed: RequestId = id.to_string().parse().unwrap();
        assert_eq!(id, parsed);
    }
}
