/// Why a candidate decision did not become an actionable proposal.
/// Closed set — the application layer needs a stable list of reasons to
/// aggregate/report on, not a free-form string.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RejectionReason {
    ModelUnavailable,
    LowConfidence,
    FeatureQualityFailure,
    ResourceExhausted,
    IncompatibleRegime,
    InsufficientData,
    EventBlackout,
}

impl RejectionReason {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::ModelUnavailable => "model_unavailable",
            Self::LowConfidence => "low_confidence",
            Self::FeatureQualityFailure => "feature_quality_failure",
            Self::ResourceExhausted => "resource_exhausted",
            Self::IncompatibleRegime => "incompatible_regime",
            Self::InsufficientData => "insufficient_data",
            Self::EventBlackout => "event_blackout",
        }
    }
}
