use std::fmt;

use crate::domain::shared::DomainError;

/// A closed set of feature identifiers — closed (not a free-form string)
/// so `FeatureSchema`/`FeatureSet` construction can't silently accept a
/// typo'd name, and so `Display`/`FromStr` round-trip losslessly for the
/// wire and for Parquet column naming.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FeatureName {
    Rsi14,
    Atr14,
    Ema9,
    Ema20,
    Ema50,
    Ema200,
    Ema20To50Distance,
    PriceToEmaDistance,
    MovingAverageSlope,
    MacdLine,
    MacdSignal,
    MacdHistogram,
    BollingerWidth,
    BollingerPosition,
    VwapDistance,
    VolumeRatio,
    AverageVolume,
    RealizedVolatility,
    RollingReturn,
    Momentum,
    RateOfChange,
    SpreadBps,
    OrderBookImbalance,
    FundingRate,
    OpenInterestChange,
    MarketRegime,
    RegimeConfidence,
    NewsSeverity,
    NewsSentiment,
    HourOfDay,
    DayOfWeek,
    Timeframe,
    CandidateStrategy,
    StrategyRawConfidence,
}

impl FeatureName {
    pub const ALL: &'static [FeatureName] = &[
        Self::Rsi14,
        Self::Atr14,
        Self::Ema9,
        Self::Ema20,
        Self::Ema50,
        Self::Ema200,
        Self::Ema20To50Distance,
        Self::PriceToEmaDistance,
        Self::MovingAverageSlope,
        Self::MacdLine,
        Self::MacdSignal,
        Self::MacdHistogram,
        Self::BollingerWidth,
        Self::BollingerPosition,
        Self::VwapDistance,
        Self::VolumeRatio,
        Self::AverageVolume,
        Self::RealizedVolatility,
        Self::RollingReturn,
        Self::Momentum,
        Self::RateOfChange,
        Self::SpreadBps,
        Self::OrderBookImbalance,
        Self::FundingRate,
        Self::OpenInterestChange,
        Self::MarketRegime,
        Self::RegimeConfidence,
        Self::NewsSeverity,
        Self::NewsSentiment,
        Self::HourOfDay,
        Self::DayOfWeek,
        Self::Timeframe,
        Self::CandidateStrategy,
        Self::StrategyRawConfidence,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Rsi14 => "rsi_14",
            Self::Atr14 => "atr_14",
            Self::Ema9 => "ema_9",
            Self::Ema20 => "ema_20",
            Self::Ema50 => "ema_50",
            Self::Ema200 => "ema_200",
            Self::Ema20To50Distance => "ema_20_50_distance",
            Self::PriceToEmaDistance => "price_ema_distance",
            Self::MovingAverageSlope => "ma_slope",
            Self::MacdLine => "macd_line",
            Self::MacdSignal => "macd_signal",
            Self::MacdHistogram => "macd_histogram",
            Self::BollingerWidth => "bollinger_width",
            Self::BollingerPosition => "bollinger_position",
            Self::VwapDistance => "vwap_distance",
            Self::VolumeRatio => "volume_ratio",
            Self::AverageVolume => "average_volume",
            Self::RealizedVolatility => "realized_volatility",
            Self::RollingReturn => "rolling_return",
            Self::Momentum => "momentum",
            Self::RateOfChange => "rate_of_change",
            Self::SpreadBps => "spread_bps",
            Self::OrderBookImbalance => "order_book_imbalance",
            Self::FundingRate => "funding_rate",
            Self::OpenInterestChange => "open_interest_change",
            Self::MarketRegime => "market_regime",
            Self::RegimeConfidence => "regime_confidence",
            Self::NewsSeverity => "news_severity",
            Self::NewsSentiment => "news_sentiment",
            Self::HourOfDay => "hour_of_day",
            Self::DayOfWeek => "day_of_week",
            Self::Timeframe => "timeframe",
            Self::CandidateStrategy => "candidate_strategy",
            Self::StrategyRawConfidence => "strategy_raw_confidence",
        }
    }

    pub fn parse(value: &str) -> Result<Self, DomainError> {
        Self::ALL
            .iter()
            .find(|f| f.as_str() == value)
            .copied()
            .ok_or(DomainError::InvalidSymbol)
    }
}

impl fmt::Display for FeatureName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_feature_round_trips_through_display_and_parse() {
        for feature in FeatureName::ALL {
            assert_eq!(FeatureName::parse(feature.as_str()).unwrap(), *feature);
        }
    }

    #[test]
    fn all_names_are_unique() {
        let mut names: Vec<&str> = FeatureName::ALL.iter().map(|f| f.as_str()).collect();
        names.sort_unstable();
        let mut deduped = names.clone();
        deduped.dedup();
        assert_eq!(names.len(), deduped.len());
    }
}
