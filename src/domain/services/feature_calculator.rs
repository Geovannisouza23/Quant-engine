use chrono::{Datelike, Timelike};
use rust_decimal::Decimal;

use crate::domain::feature::{
    Feature, FeatureContext, FeatureName, FeatureSet, FeatureValue, FeatureVersion,
};
use crate::domain::indicator::{
    Atr, Bollinger, Ema, Indicator, Macd, Momentum, RateOfChange, Rsi, average_volume,
    distance_from_last, volume_ratio,
};
use crate::domain::market::{MarketDataQualityReport, Symbol, Timeframe};
use crate::domain::shared::{FeatureSetId, Timestamp, checked_div};

use super::RegimeDetector;

/// The dispatcher for every feature in `FeatureName::ALL`. Most features
/// are thin wrappers over `domain::indicator` calculators (already unit
/// tested there); a handful are genuinely new here (order book
/// imbalance/spread, funding, OI change — from the new market snapshot
/// types; hour-of-day/day-of-week/timeframe/candidate-strategy —
/// trivial passthroughs). Every division goes through `checked_div`;
/// every warm-up-insufficient case pushes `Feature::missing(name)`
/// rather than a sentinel value or an error — a `FeatureSet` with some
/// missing features is still valid, per `FeatureSchema::nullable`.
///
/// `feature_set_id`/`calculation_timestamp` are supplied by the caller
/// (sourced from the application layer's `IdentifierGenerator`/`Clock`
/// output ports) rather than generated here — this function stays a pure
/// function of its inputs, never touching a clock or an RNG itself.
#[allow(clippy::too_many_arguments)]
pub fn calculate_feature_set(
    ctx: &FeatureContext,
    symbol: &Symbol,
    timeframe: Timeframe,
    schema_version: FeatureVersion,
    regime_detector: &dyn RegimeDetector,
    quality: MarketDataQualityReport,
    feature_set_id: FeatureSetId,
    calculation_timestamp: Timestamp,
) -> FeatureSet {
    let candles = ctx.candles;
    let mut features = Vec::with_capacity(FeatureName::ALL.len());

    // --- thin indicator wrappers --------------------------------------
    push_numeric(
        &mut features,
        FeatureName::Rsi14,
        Rsi::new(14)
            .ok()
            .and_then(|i| i.compute(candles).ok())
            .and_then(|v| v.last().copied()),
    );
    push_numeric(
        &mut features,
        FeatureName::Atr14,
        Atr::new(14)
            .ok()
            .and_then(|i| i.compute(candles).ok())
            .and_then(|v| v.last().copied()),
    );

    let ema9 = Ema::new(9)
        .ok()
        .and_then(|i| i.compute(candles).ok())
        .and_then(|v| v.last().copied());
    let ema20_series = Ema::new(20).ok().and_then(|i| i.compute(candles).ok());
    let ema50_series = Ema::new(50).ok().and_then(|i| i.compute(candles).ok());
    let ema200 = Ema::new(200)
        .ok()
        .and_then(|i| i.compute(candles).ok())
        .and_then(|v| v.last().copied());
    let ema20 = ema20_series.as_ref().and_then(|v| v.last().copied());
    let ema50 = ema50_series.as_ref().and_then(|v| v.last().copied());
    push_numeric(&mut features, FeatureName::Ema9, ema9);
    push_numeric(&mut features, FeatureName::Ema20, ema20);
    push_numeric(&mut features, FeatureName::Ema50, ema50);
    push_numeric(&mut features, FeatureName::Ema200, ema200);

    let ema20_50_distance = match (ema20, ema50) {
        (Some(fast), Some(slow)) => checked_div(fast - slow, slow),
        _ => None,
    };
    push_numeric(
        &mut features,
        FeatureName::Ema20To50Distance,
        ema20_50_distance,
    );

    let last_close = candles.last().map(|c| c.close().value());
    let price_ema_distance = match (last_close, ema20) {
        (Some(price), Some(ema)) => checked_div(price - ema, ema),
        _ => None,
    };
    push_numeric(
        &mut features,
        FeatureName::PriceToEmaDistance,
        price_ema_distance,
    );

    let ma_slope = ema20_series.as_ref().and_then(|series| {
        if series.len() < 5 {
            None
        } else {
            #[allow(clippy::indexing_slicing)]
            let earlier = series[series.len() - 5];
            #[allow(clippy::indexing_slicing)]
            let latest = series[series.len() - 1];
            checked_div(latest - earlier, earlier)
        }
    });
    push_numeric(&mut features, FeatureName::MovingAverageSlope, ma_slope);

    let macd = Macd::standard().compute(candles).ok();
    push_numeric(
        &mut features,
        FeatureName::MacdLine,
        macd.as_ref().and_then(|m| m.macd_line.last().copied()),
    );
    push_numeric(
        &mut features,
        FeatureName::MacdSignal,
        macd.as_ref().and_then(|m| m.signal_line.last().copied()),
    );
    push_numeric(
        &mut features,
        FeatureName::MacdHistogram,
        macd.as_ref().and_then(|m| m.histogram.last().copied()),
    );

    let bands = Bollinger::new(20, rust_decimal_macros::dec!(2))
        .ok()
        .and_then(|i| i.compute(candles).ok());
    let bollinger_width = bands.as_ref().and_then(|b| b.width().last().copied());
    let bollinger_position = match (&bands, last_close) {
        (Some(b), Some(price)) if !b.middle.is_empty() => b.position_of(b.middle.len() - 1, price),
        _ => None,
    };
    push_numeric(&mut features, FeatureName::BollingerWidth, bollinger_width);
    push_numeric(
        &mut features,
        FeatureName::BollingerPosition,
        bollinger_position,
    );

    push_numeric(
        &mut features,
        FeatureName::VwapDistance,
        distance_from_last(candles, 20).ok().flatten(),
    );
    push_numeric(
        &mut features,
        FeatureName::VolumeRatio,
        volume_ratio(candles, 20),
    );
    push_numeric(
        &mut features,
        FeatureName::AverageVolume,
        average_volume(candles, 20),
    );
    push_numeric(
        &mut features,
        FeatureName::RealizedVolatility,
        realized_volatility(candles, 20),
    );
    push_numeric(
        &mut features,
        FeatureName::RollingReturn,
        rolling_return(candles, 10),
    );
    push_numeric(
        &mut features,
        FeatureName::Momentum,
        Momentum::new(10)
            .ok()
            .and_then(|i| i.compute(candles).ok())
            .and_then(|v| v.last().copied()),
    );
    push_numeric(
        &mut features,
        FeatureName::RateOfChange,
        RateOfChange::new(10)
            .ok()
            .and_then(|i| i.compute(candles).ok())
            .and_then(|v| v.last().copied()),
    );

    // --- net-new: market microstructure / derivatives ------------------
    push_numeric(
        &mut features,
        FeatureName::SpreadBps,
        ctx.order_book.and_then(|ob| ob.spread_bps()),
    );
    push_numeric(
        &mut features,
        FeatureName::OrderBookImbalance,
        ctx.order_book.and_then(|ob| ob.imbalance()),
    );
    push_numeric(
        &mut features,
        FeatureName::FundingRate,
        ctx.funding.map(|f| f.funding_rate()),
    );
    push_numeric(
        &mut features,
        FeatureName::OpenInterestChange,
        match (ctx.open_interest, ctx.previous_open_interest) {
            (Some(current), Some(previous)) => Some(current.change_from(previous)),
            _ => None,
        },
    );

    // --- regime ---------------------------------------------------------
    let detection = regime_detector.detect(candles, ctx.news).ok();
    features.push(Feature::new(
        FeatureName::MarketRegime,
        detection
            .as_ref()
            .map(|d| FeatureValue::Categorical(d.regime.as_str().to_string())),
    ));
    features.push(Feature::new(
        FeatureName::RegimeConfidence,
        detection
            .as_ref()
            .map(|d| FeatureValue::Numeric(d.confidence.value())),
    ));

    // --- news passthrough -------------------------------------------
    features.push(Feature::new(
        FeatureName::NewsSeverity,
        ctx.news
            .map(|n| FeatureValue::Categorical(format!("{:?}", n.severity()))),
    ));
    features.push(Feature::new(
        FeatureName::NewsSentiment,
        ctx.news
            .map(|n| FeatureValue::Categorical(format!("{:?}", n.direction()))),
    ));

    // --- calendar / trivial passthroughs --------------------------------
    let observation_timestamp = candles
        .last()
        .map(|c| c.close_time())
        .unwrap_or(calculation_timestamp);
    push_numeric(
        &mut features,
        FeatureName::HourOfDay,
        Some(Decimal::from(observation_timestamp.value().hour())),
    );
    push_numeric(
        &mut features,
        FeatureName::DayOfWeek,
        Some(Decimal::from(
            observation_timestamp
                .value()
                .weekday()
                .num_days_from_monday(),
        )),
    );
    features.push(Feature::present(
        FeatureName::Timeframe,
        FeatureValue::Categorical(timeframe.as_str().to_string()),
    ));

    features.push(Feature::new(
        FeatureName::CandidateStrategy,
        ctx.strategy_evaluation
            .map(|(name, _)| FeatureValue::Categorical(name.to_string())),
    ));
    push_numeric(
        &mut features,
        FeatureName::StrategyRawConfidence,
        ctx.strategy_evaluation
            .map(|(_, result)| result.confidence.value()),
    );

    FeatureSet {
        feature_set_id,
        schema_version,
        symbol: symbol.clone(),
        timeframe,
        observation_timestamp,
        calculation_timestamp,
        features,
        quality,
        source_data_version: "candles-v1".to_string(),
    }
}

fn push_numeric(features: &mut Vec<Feature>, name: FeatureName, value: Option<Decimal>) {
    features.push(Feature::new(name, value.map(FeatureValue::Numeric)));
}

/// Close-to-close standard deviation of returns over the trailing
/// `period` candles — a feature-layer statistic, not one of the 16
/// `domain::indicator` calculators (those operate on price/volume series
/// directly; this operates on *returns*, a derived series).
fn realized_volatility(
    candles: &[crate::domain::market::Candle],
    period: usize,
) -> Option<Decimal> {
    if candles.len() < period + 1 {
        return None;
    }
    let start = candles.len() - period - 1;
    #[allow(clippy::indexing_slicing)]
    let window = &candles[start..];
    let returns: Vec<Decimal> = window
        .windows(2)
        .filter_map(|w| {
            checked_div(
                w[1].close().value() - w[0].close().value(),
                w[0].close().value(),
            )
        })
        .collect();
    if returns.is_empty() {
        return None;
    }
    let n = Decimal::from(returns.len());
    let mean = checked_div(returns.iter().sum(), n)?;
    let variance = checked_div(returns.iter().map(|r| (*r - mean) * (*r - mean)).sum(), n)?;
    use rust_decimal::MathematicalOps;
    variance.sqrt()
}

fn rolling_return(candles: &[crate::domain::market::Candle], period: usize) -> Option<Decimal> {
    if candles.len() <= period {
        return None;
    }
    let last = candles.last()?.close().value();
    #[allow(clippy::indexing_slicing)]
    let previous = candles[candles.len() - 1 - period].close().value();
    checked_div(last - previous, previous)
}

#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;

    use super::*;
    use crate::domain::market::{Candle, Symbol as MarketSymbol};
    use crate::domain::services::DefaultRegimeDetector;
    use crate::domain::shared::{Id, Price, Quantity};

    fn candle(minute: i64, close: Decimal) -> Candle {
        let open_time = Timestamp::new(chrono::DateTime::from_timestamp(minute * 60, 0).unwrap());
        let close_time =
            Timestamp::new(chrono::DateTime::from_timestamp((minute + 1) * 60, 0).unwrap());
        Candle::new(
            MarketSymbol::new("BTCUSDT").unwrap(),
            Timeframe::M1,
            open_time,
            close_time,
            Price::new(close).unwrap(),
            Price::new(close + dec!(2)).unwrap(),
            Price::new((close - dec!(2)).max(dec!(0.01))).unwrap(),
            Price::new(close).unwrap(),
            Quantity::new(dec!(10)).unwrap(),
            true,
        )
        .unwrap()
    }

    fn empty_quality() -> MarketDataQualityReport {
        MarketDataQualityReport {
            total_candles: 0,
            valid_candles: 0,
            duplicate_candles: 0,
            gap_count: 0,
            out_of_order_candles: 0,
            stale_candles: 0,
            incomplete_candles: 0,
            quality_score: crate::domain::shared::Percentage::new(Decimal::ONE),
            warnings: Vec::new(),
        }
    }

    #[test]
    fn produces_one_entry_per_declared_feature_name() {
        let candles: Vec<Candle> = (0..250)
            .map(|i| candle(i, dec!(100) + Decimal::from(i)))
            .collect();
        let ctx = FeatureContext {
            candles: &candles,
            order_book: None,
            funding: None,
            open_interest: None,
            previous_open_interest: None,
            news: None,
            strategy_evaluation: None,
        };
        let detector = DefaultRegimeDetector::default();
        let set = calculate_feature_set(
            &ctx,
            &MarketSymbol::new("BTCUSDT").unwrap(),
            Timeframe::M1,
            FeatureVersion::new("v1").unwrap(),
            &detector,
            empty_quality(),
            Id::generate(),
            Timestamp::now(),
        );
        assert_eq!(set.features.len(), FeatureName::ALL.len());
    }

    #[test]
    fn insufficient_warmup_yields_missing_not_error() {
        let candles: Vec<Candle> = (0..5).map(|i| candle(i, dec!(100))).collect();
        let ctx = FeatureContext {
            candles: &candles,
            order_book: None,
            funding: None,
            open_interest: None,
            previous_open_interest: None,
            news: None,
            strategy_evaluation: None,
        };
        let detector = DefaultRegimeDetector::default();
        let set = calculate_feature_set(
            &ctx,
            &MarketSymbol::new("BTCUSDT").unwrap(),
            Timeframe::M1,
            FeatureVersion::new("v1").unwrap(),
            &detector,
            empty_quality(),
            Id::generate(),
            Timestamp::now(),
        );
        let ema200 = set
            .features
            .iter()
            .find(|f| f.name == FeatureName::Ema200)
            .unwrap();
        assert!(ema200.value.is_none());
    }

    #[test]
    fn same_input_yields_hash_identical_feature_sets() {
        let candles: Vec<Candle> = (0..250)
            .map(|i| candle(i, dec!(100) + Decimal::from(i)))
            .collect();
        let ctx = FeatureContext {
            candles: &candles,
            order_book: None,
            funding: None,
            open_interest: None,
            previous_open_interest: None,
            news: None,
            strategy_evaluation: None,
        };
        let detector = DefaultRegimeDetector::default();
        let a = calculate_feature_set(
            &ctx,
            &MarketSymbol::new("BTCUSDT").unwrap(),
            Timeframe::M1,
            FeatureVersion::new("v1").unwrap(),
            &detector,
            empty_quality(),
            Id::generate(),
            Timestamp::now(),
        );
        let b = calculate_feature_set(
            &ctx,
            &MarketSymbol::new("BTCUSDT").unwrap(),
            Timeframe::M1,
            FeatureVersion::new("v1").unwrap(),
            &detector,
            empty_quality(),
            Id::generate(),
            Timestamp::now(),
        );
        assert_eq!(a.deterministic_hash(), b.deterministic_hash());
    }
}
