use super::feature_name::FeatureName;
use super::feature_version::FeatureVersion;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeatureDataType {
    Numeric,
    Categorical,
    Bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeatureSource {
    Indicator,
    MarketMicrostructure,
    Derivatives,
    Regime,
    News,
    Calendar,
    Strategy,
}

/// Per-feature contract: name, version, type, and whether it may be
/// absent. `GetFeatureSchema` returns a `FeatureSchemaSet` for the
/// currently active `FeatureVersion`.
#[derive(Debug, Clone)]
pub struct FeatureSchema {
    pub name: FeatureName,
    pub version: FeatureVersion,
    pub data_type: FeatureDataType,
    pub description: &'static str,
    pub nullable: bool,
    pub source: FeatureSource,
}

/// The full set of per-feature schemas for one `FeatureVersion`.
#[derive(Debug, Clone)]
pub struct FeatureSchemaSet {
    pub version: FeatureVersion,
    pub schemas: Vec<FeatureSchema>,
}

impl FeatureSchemaSet {
    pub fn get(&self, name: FeatureName) -> Option<&FeatureSchema> {
        self.schemas.iter().find(|s| s.name == name)
    }

    /// The canonical schema for `FeatureVersion` `"v1"` — one entry per
    /// `FeatureName::ALL`, with `data_type`/`nullable`/`source` matching
    /// exactly what `domain::services::feature_calculator::
    /// calculate_feature_set` actually produces for that name. Keep the
    /// two in sync if either changes; there is no macro/derive tying
    /// them together automatically.
    pub fn v1(version: FeatureVersion) -> Self {
        let schema = |name: FeatureName,
                      data_type: FeatureDataType,
                      description: &'static str,
                      nullable: bool,
                      source: FeatureSource| FeatureSchema {
            name,
            version: version.clone(),
            data_type,
            description,
            nullable,
            source,
        };

        let schemas = vec![
            schema(
                FeatureName::Rsi14,
                FeatureDataType::Numeric,
                "14-period RSI",
                true,
                FeatureSource::Indicator,
            ),
            schema(
                FeatureName::Atr14,
                FeatureDataType::Numeric,
                "14-period Average True Range",
                true,
                FeatureSource::Indicator,
            ),
            schema(
                FeatureName::Ema9,
                FeatureDataType::Numeric,
                "9-period EMA",
                true,
                FeatureSource::Indicator,
            ),
            schema(
                FeatureName::Ema20,
                FeatureDataType::Numeric,
                "20-period EMA",
                true,
                FeatureSource::Indicator,
            ),
            schema(
                FeatureName::Ema50,
                FeatureDataType::Numeric,
                "50-period EMA",
                true,
                FeatureSource::Indicator,
            ),
            schema(
                FeatureName::Ema200,
                FeatureDataType::Numeric,
                "200-period EMA",
                true,
                FeatureSource::Indicator,
            ),
            schema(
                FeatureName::Ema20To50Distance,
                FeatureDataType::Numeric,
                "relative distance between EMA20 and EMA50",
                true,
                FeatureSource::Indicator,
            ),
            schema(
                FeatureName::PriceToEmaDistance,
                FeatureDataType::Numeric,
                "relative distance between last close and EMA20",
                true,
                FeatureSource::Indicator,
            ),
            schema(
                FeatureName::MovingAverageSlope,
                FeatureDataType::Numeric,
                "EMA20 slope over the last 2 candles",
                true,
                FeatureSource::Indicator,
            ),
            schema(
                FeatureName::MacdLine,
                FeatureDataType::Numeric,
                "MACD line",
                true,
                FeatureSource::Indicator,
            ),
            schema(
                FeatureName::MacdSignal,
                FeatureDataType::Numeric,
                "MACD signal line",
                true,
                FeatureSource::Indicator,
            ),
            schema(
                FeatureName::MacdHistogram,
                FeatureDataType::Numeric,
                "MACD histogram",
                true,
                FeatureSource::Indicator,
            ),
            schema(
                FeatureName::BollingerWidth,
                FeatureDataType::Numeric,
                "Bollinger Band width",
                true,
                FeatureSource::Indicator,
            ),
            schema(
                FeatureName::BollingerPosition,
                FeatureDataType::Numeric,
                "position of last close within the Bollinger Bands",
                true,
                FeatureSource::Indicator,
            ),
            schema(
                FeatureName::VwapDistance,
                FeatureDataType::Numeric,
                "relative distance between last close and VWAP",
                true,
                FeatureSource::Indicator,
            ),
            schema(
                FeatureName::VolumeRatio,
                FeatureDataType::Numeric,
                "last candle volume over its rolling average",
                true,
                FeatureSource::Indicator,
            ),
            schema(
                FeatureName::AverageVolume,
                FeatureDataType::Numeric,
                "rolling average volume",
                true,
                FeatureSource::Indicator,
            ),
            schema(
                FeatureName::RealizedVolatility,
                FeatureDataType::Numeric,
                "realized volatility of returns",
                true,
                FeatureSource::Indicator,
            ),
            schema(
                FeatureName::RollingReturn,
                FeatureDataType::Numeric,
                "rolling period return",
                true,
                FeatureSource::Indicator,
            ),
            schema(
                FeatureName::Momentum,
                FeatureDataType::Numeric,
                "price momentum",
                true,
                FeatureSource::Indicator,
            ),
            schema(
                FeatureName::RateOfChange,
                FeatureDataType::Numeric,
                "rate of change",
                true,
                FeatureSource::Indicator,
            ),
            schema(
                FeatureName::SpreadBps,
                FeatureDataType::Numeric,
                "bid/ask spread in basis points",
                true,
                FeatureSource::MarketMicrostructure,
            ),
            schema(
                FeatureName::OrderBookImbalance,
                FeatureDataType::Numeric,
                "order book bid/ask size imbalance",
                true,
                FeatureSource::MarketMicrostructure,
            ),
            schema(
                FeatureName::FundingRate,
                FeatureDataType::Numeric,
                "current perpetual funding rate",
                true,
                FeatureSource::Derivatives,
            ),
            schema(
                FeatureName::OpenInterestChange,
                FeatureDataType::Numeric,
                "relative change in open interest",
                true,
                FeatureSource::Derivatives,
            ),
            schema(
                FeatureName::MarketRegime,
                FeatureDataType::Categorical,
                "detected market regime",
                true,
                FeatureSource::Regime,
            ),
            schema(
                FeatureName::RegimeConfidence,
                FeatureDataType::Numeric,
                "confidence of the detected regime",
                true,
                FeatureSource::Regime,
            ),
            schema(
                FeatureName::NewsSeverity,
                FeatureDataType::Categorical,
                "severity of the active news/event context, if any",
                true,
                FeatureSource::News,
            ),
            schema(
                FeatureName::NewsSentiment,
                FeatureDataType::Categorical,
                "direction of the active news/event context, if any",
                true,
                FeatureSource::News,
            ),
            schema(
                FeatureName::HourOfDay,
                FeatureDataType::Numeric,
                "UTC hour of the observation timestamp",
                false,
                FeatureSource::Calendar,
            ),
            schema(
                FeatureName::DayOfWeek,
                FeatureDataType::Numeric,
                "UTC day of week of the observation timestamp (0 = Monday)",
                false,
                FeatureSource::Calendar,
            ),
            schema(
                FeatureName::Timeframe,
                FeatureDataType::Categorical,
                "candle timeframe this feature set was computed from",
                false,
                FeatureSource::Calendar,
            ),
            schema(
                FeatureName::CandidateStrategy,
                FeatureDataType::Categorical,
                "strategy that produced the evaluated signal, if any",
                true,
                FeatureSource::Strategy,
            ),
            schema(
                FeatureName::StrategyRawConfidence,
                FeatureDataType::Numeric,
                "raw (pre-adjustment) confidence of the evaluated signal, if any",
                true,
                FeatureSource::Strategy,
            ),
        ];

        Self { version, schemas }
    }
}
