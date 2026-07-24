use crate::application::dto::{EvaluateSignalResponseDto, FeatureEntryDto};
use crate::domain::feature::{Feature, FeatureValue};
use crate::domain::market::MarketRegime;
use crate::domain::signal::{SignalAction, TradeSignal};

use super::MappingError;

pub fn signal_action_to_str(action: SignalAction) -> &'static str {
    match action {
        SignalAction::Buy => "BUY",
        SignalAction::Sell => "SELL",
        SignalAction::Hold => "HOLD",
    }
}

pub fn market_regime_to_str(regime: MarketRegime) -> &'static str {
    regime.as_str()
}

pub fn market_regime_from_str(value: &str) -> Result<MarketRegime, MappingError> {
    let regime = match value {
        "trending_up" => MarketRegime::TrendingUp,
        "trending_down" => MarketRegime::TrendingDown,
        "ranging" => MarketRegime::Ranging,
        "high_volatility" => MarketRegime::HighVolatility,
        "low_volatility" => MarketRegime::LowVolatility,
        "breakout" => MarketRegime::Breakout,
        "panic" => MarketRegime::Panic,
        "illiquid" => MarketRegime::Illiquid,
        "news_event" => MarketRegime::NewsEvent,
        "unknown" => MarketRegime::Unknown,
        other => {
            return Err(MappingError::InvalidEnumValue {
                field: "market_regime",
                value: other.to_string(),
            });
        }
    };
    Ok(regime)
}

pub fn feature_entry_to_dto(feature: &Feature) -> FeatureEntryDto {
    let (numeric_value, categorical_value, bool_value) = match &feature.value {
        Some(FeatureValue::Numeric(v)) => (Some(v.normalize().to_string()), None, None),
        Some(FeatureValue::Categorical(v)) => (None, Some(v.clone()), None),
        Some(FeatureValue::Bool(v)) => (None, None, Some(*v)),
        None => (None, None, None),
    };
    FeatureEntryDto {
        name: feature.name.to_string(),
        numeric_value,
        categorical_value,
        bool_value,
    }
}

/// Builds the response DTO for `EvaluateSignal` from a finished
/// `TradeSignal`, without a model prediction attached (the
/// `EvaluateSignal` use case fills `model_prediction`/`model_version`/
/// `inference_mode` in separately when `InferenceMode` calls for it —
/// this mapper only owns the signal-shaped fields).
pub fn trade_signal_to_dto(
    signal: &TradeSignal,
    feature_version: &str,
    features: Vec<FeatureEntryDto>,
    data_quality: crate::application::dto::DataQualityReportDto,
    engine_version: &str,
) -> Result<EvaluateSignalResponseDto, MappingError> {
    let prices = signal.prices();
    Ok(EvaluateSignalResponseDto {
        signal_id: signal.id().to_string(),
        action: signal_action_to_str(signal.action()).to_string(),
        strategy: signal.strategy().to_string(),
        strategy_version: signal.strategy_version().to_string(),
        feature_version: feature_version.to_string(),
        market_regime: market_regime_to_str(signal.regime()).to_string(),
        entry_price: prices.map(|p| p.entry.value().to_string()),
        stop_price: prices.map(|p| p.stop.value().to_string()),
        target_price: prices.map(|p| p.target.value().to_string()),
        raw_confidence: signal.confidence().to_string(),
        model_prediction: None,
        adjusted_confidence: signal.confidence().to_string(),
        reasons: signal.reasons().iter().map(|r| r.to_string()).collect(),
        indicators_used: Vec::new(),
        features,
        data_quality,
        engine_version: engine_version.to_string(),
        model_version: None,
        inference_mode: "DISABLED".to_string(),
        created_at: signal.created_at().value(),
        valid_until: signal.valid_until().value(),
    })
}
