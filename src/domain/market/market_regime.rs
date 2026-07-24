use std::fmt;

/// 10 states — a deliberate redesign of trading-core's 3-state placeholder
/// enum (`TRENDING | RANGE_BOUND | VOLATILE`); see docs/decisions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MarketRegime {
    TrendingUp,
    TrendingDown,
    Ranging,
    HighVolatility,
    LowVolatility,
    Breakout,
    Panic,
    Illiquid,
    NewsEvent,
    Unknown,
}

impl MarketRegime {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::TrendingUp => "trending_up",
            Self::TrendingDown => "trending_down",
            Self::Ranging => "ranging",
            Self::HighVolatility => "high_volatility",
            Self::LowVolatility => "low_volatility",
            Self::Breakout => "breakout",
            Self::Panic => "panic",
            Self::Illiquid => "illiquid",
            Self::NewsEvent => "news_event",
            Self::Unknown => "unknown",
        }
    }

    /// Whether `self` is one of the regimes a strategy declares itself
    /// compatible with — used by `EnsembleStrategy` to filter out
    /// contributions from strategies that don't apply to the current
    /// regime before combining signals.
    pub fn compatible_with(&self, declared: &[MarketRegime]) -> bool {
        declared.is_empty() || declared.contains(self)
    }
}

impl fmt::Display for MarketRegime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_declared_list_means_universally_compatible() {
        assert!(MarketRegime::Panic.compatible_with(&[]));
    }

    #[test]
    fn membership_check_works() {
        let declared = [MarketRegime::TrendingUp, MarketRegime::TrendingDown];
        assert!(MarketRegime::TrendingUp.compatible_with(&declared));
        assert!(!MarketRegime::Ranging.compatible_with(&declared));
    }
}
