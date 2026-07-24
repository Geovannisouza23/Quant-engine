use crate::domain::market::Symbol;
use crate::domain::signal::Confidence;

/// Field-for-field mirror of trading-core's already-accepted
/// `internal/contracts/schemas/llm/event_assessment.schema.json` — the
/// Rust side deliberately does not invent a divergent shape for the same
/// data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NewsDirection {
    Bullish,
    Bearish,
    Neutral,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NewsSeverity {
    Low,
    Medium,
    High,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewsContext {
    event_type: String,
    direction: NewsDirection,
    severity: NewsSeverity,
    confidence: Confidence,
    affected_assets: Vec<Symbol>,
    action: String,
    source_count: u32,
    has_official_source: bool,
}

impl NewsContext {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        event_type: impl Into<String>,
        direction: NewsDirection,
        severity: NewsSeverity,
        confidence: Confidence,
        affected_assets: Vec<Symbol>,
        action: impl Into<String>,
        source_count: u32,
        has_official_source: bool,
    ) -> Self {
        Self {
            event_type: event_type.into(),
            direction,
            severity,
            confidence,
            affected_assets,
            action: action.into(),
            source_count,
            has_official_source,
        }
    }

    pub fn event_type(&self) -> &str {
        &self.event_type
    }
    pub fn direction(&self) -> NewsDirection {
        self.direction
    }
    pub fn severity(&self) -> NewsSeverity {
        self.severity
    }
    pub fn confidence(&self) -> Confidence {
        self.confidence
    }
    pub fn affected_assets(&self) -> &[Symbol] {
        &self.affected_assets
    }
    pub fn action(&self) -> &str {
        &self.action
    }
    pub fn source_count(&self) -> u32 {
        self.source_count
    }
    pub fn has_official_source(&self) -> bool {
        self.has_official_source
    }

    pub fn affects(&self, symbol: &Symbol) -> bool {
        self.affected_assets.iter().any(|s| s == symbol)
    }
}
