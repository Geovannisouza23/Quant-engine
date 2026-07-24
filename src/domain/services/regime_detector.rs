use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use thiserror::Error;

use crate::domain::event::{EventSeverity, NewsContext, NewsSeverity};
use crate::domain::indicator::{
    Atr, Bollinger, Ema, HighestHigh, Indicator, LowestLow, Momentum, VolumeMovingAverage,
};
use crate::domain::market::{Candle, MarketRegime};
use crate::domain::shared::{Timestamp, checked_div};
use crate::domain::signal::{Confidence, Reason};

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum RegimeDetectionError {
    #[error("regime detection needs at least {minimum} candles, got {found}")]
    InsufficientData { minimum: usize, found: usize },
}

#[derive(Debug, Clone)]
pub struct RegimeDetection {
    pub regime: MarketRegime,
    pub confidence: Confidence,
    pub reasons: Vec<Reason>,
    pub indicators_used: Vec<String>,
    pub created_at: Timestamp,
    pub valid_until: Timestamp,
    pub detector_version: String,
}

pub trait RegimeDetector: Send + Sync {
    fn detect(
        &self,
        candles: &[Candle],
        news: Option<&NewsContext>,
    ) -> Result<RegimeDetection, RegimeDetectionError>;
}

/// Thresholds are struct fields, not hardcoded literals, so the
/// composition root can source them from `config::strategies` without
/// this type ever touching `std::env` itself.
#[derive(Debug, Clone, Copy)]
pub struct RegimeThresholds {
    pub minimum_candles: usize,
    pub high_volatility_atr_ratio: Decimal,
    pub low_volatility_atr_ratio: Decimal,
    pub panic_volume_ratio: Decimal,
    pub illiquid_volume_ratio: Decimal,
    pub breakout_bollinger_expansion: Decimal,
}

impl Default for RegimeThresholds {
    fn default() -> Self {
        Self {
            minimum_candles: 55,
            high_volatility_atr_ratio: dec!(0.03),
            low_volatility_atr_ratio: dec!(0.005),
            panic_volume_ratio: dec!(3),
            illiquid_volume_ratio: dec!(0.3),
            breakout_bollinger_expansion: dec!(1.3),
        }
    }
}

/// Combines EMA slope, ATR-normalized volatility, Bollinger-width
/// expansion, volume, momentum, and swing structure into one of the 10
/// `MarketRegime` states via a deterministic, weighted-threshold
/// decision tree. `news` (when present and severe enough) takes
/// precedence over the price-action classification — a confirmed
/// high-impact news event is a stronger, more direct signal than
/// inferring "News Event" from price action alone.
pub struct DefaultRegimeDetector {
    thresholds: RegimeThresholds,
    version: String,
}

impl DefaultRegimeDetector {
    pub fn new(thresholds: RegimeThresholds, version: impl Into<String>) -> Self {
        Self {
            thresholds,
            version: version.into(),
        }
    }
}

impl Default for DefaultRegimeDetector {
    fn default() -> Self {
        Self::new(RegimeThresholds::default(), "1.0.0")
    }
}

impl RegimeDetector for DefaultRegimeDetector {
    fn detect(
        &self,
        candles: &[Candle],
        news: Option<&NewsContext>,
    ) -> Result<RegimeDetection, RegimeDetectionError> {
        let t = &self.thresholds;
        if candles.len() < t.minimum_candles {
            return Err(RegimeDetectionError::InsufficientData {
                minimum: t.minimum_candles,
                found: candles.len(),
            });
        }

        let now = candles
            .last()
            .map(|c| c.close_time())
            .unwrap_or_else(Timestamp::now);
        let mut indicators_used = Vec::new();
        let mut reasons = Vec::new();

        if let Some(context) = news
            && context.severity() >= NewsSeverity::High
        {
            reasons.push(Reason::new(format!(
                "high-severity news event: {}",
                context.event_type()
            )));
            return Ok(RegimeDetection {
                regime: MarketRegime::NewsEvent,
                confidence: Confidence::new(context.confidence().value())
                    .unwrap_or_else(|_| Confidence::zero()),
                reasons,
                indicators_used,
                created_at: now,
                valid_until: now,
                detector_version: self.version.clone(),
            });
        }
        let _ = EventSeverity::Low; // kept in scope for downstream extension (event-based blackouts)

        let close = candles
            .last()
            .map(|c| c.close().value())
            .unwrap_or(Decimal::ZERO);

        let ema20 = Ema::new(20).map_err(|_| RegimeDetectionError::InsufficientData {
            minimum: t.minimum_candles,
            found: candles.len(),
        })?;
        let ema50 = Ema::new(50).map_err(|_| RegimeDetectionError::InsufficientData {
            minimum: t.minimum_candles,
            found: candles.len(),
        })?;
        let ema20_values = ema20.compute(candles).unwrap_or_default();
        let ema50_values = ema50.compute(candles).unwrap_or_default();
        indicators_used.push("ema20".to_string());
        indicators_used.push("ema50".to_string());

        let atr = Atr::new(14).map_err(|_| RegimeDetectionError::InsufficientData {
            minimum: t.minimum_candles,
            found: candles.len(),
        })?;
        let atr_values = atr.compute(candles).unwrap_or_default();
        indicators_used.push("atr14".to_string());
        let atr_ratio = atr_values
            .last()
            .and_then(|&last| checked_div(last, close))
            .unwrap_or(Decimal::ZERO);

        let bollinger =
            Bollinger::new(20, dec!(2)).map_err(|_| RegimeDetectionError::InsufficientData {
                minimum: t.minimum_candles,
                found: candles.len(),
            })?;
        let bands =
            bollinger
                .compute(candles)
                .unwrap_or(crate::domain::indicator::BollingerBands {
                    middle: Vec::new(),
                    upper: Vec::new(),
                    lower: Vec::new(),
                });
        indicators_used.push("bollinger20".to_string());
        let widths = bands.width();
        let bollinger_expansion = match (widths.len() >= 5, widths.last()) {
            (true, Some(&last)) => {
                #[allow(clippy::indexing_slicing)]
                let earlier = widths[widths.len() - 5];
                checked_div(last, earlier).unwrap_or(Decimal::ONE)
            }
            _ => Decimal::ONE,
        };

        let volume_ma =
            VolumeMovingAverage::new(20).map_err(|_| RegimeDetectionError::InsufficientData {
                minimum: t.minimum_candles,
                found: candles.len(),
            })?;
        let volume_ma_values = volume_ma.compute(candles).unwrap_or_default();
        indicators_used.push("volume_ma20".to_string());
        let current_volume = candles
            .last()
            .map(|c| c.volume().value())
            .unwrap_or(Decimal::ZERO);
        let volume_ratio = volume_ma_values
            .last()
            .and_then(|&avg| checked_div(current_volume, avg))
            .unwrap_or(Decimal::ONE);

        let momentum = Momentum::new(10).map_err(|_| RegimeDetectionError::InsufficientData {
            minimum: t.minimum_candles,
            found: candles.len(),
        })?;
        let momentum_values = momentum.compute(candles).unwrap_or_default();
        indicators_used.push("momentum10".to_string());
        let momentum_last = momentum_values.last().copied().unwrap_or(Decimal::ZERO);

        let highest_high = HighestHigh::new(20)
            .ok()
            .and_then(|i| i.compute(candles).ok())
            .unwrap_or_default();
        let lowest_low = LowestLow::new(20)
            .ok()
            .and_then(|i| i.compute(candles).ok())
            .unwrap_or_default();
        indicators_used.push("highest_high20".to_string());
        indicators_used.push("lowest_low20".to_string());
        let broke_highest_high = matches!((candles.last(), highest_high.last()), (Some(c), Some(&hh)) if c.close().value() >= hh);
        let broke_lowest_low = matches!((candles.last(), lowest_low.last()), (Some(c), Some(&ll)) if c.close().value() <= ll);

        let ema20_last = ema20_values.last().copied().unwrap_or(close);
        let ema50_last = ema50_values.last().copied().unwrap_or(close);
        let ema20_slope = match ema20_values.len() >= 5 {
            true => {
                #[allow(clippy::indexing_slicing)]
                let earlier = ema20_values[ema20_values.len() - 5];
                ema20_last - earlier
            }
            false => Decimal::ZERO,
        };

        // --- Decision tree ---------------------------------------------
        if atr_ratio >= t.high_volatility_atr_ratio && volume_ratio >= t.panic_volume_ratio {
            reasons.push(Reason::new("extreme volatility with volume spike"));
            return Ok(build(
                MarketRegime::Panic,
                dec!(0.8),
                reasons,
                indicators_used,
                now,
                &self.version,
            ));
        }
        if volume_ratio <= t.illiquid_volume_ratio {
            reasons.push(Reason::new(
                "volume far below average — illiquid conditions",
            ));
            return Ok(build(
                MarketRegime::Illiquid,
                dec!(0.6),
                reasons,
                indicators_used,
                now,
                &self.version,
            ));
        }
        if (broke_highest_high || broke_lowest_low)
            && bollinger_expansion >= t.breakout_bollinger_expansion
        {
            reasons.push(Reason::new(
                "price broke recent range with expanding volatility",
            ));
            return Ok(build(
                MarketRegime::Breakout,
                dec!(0.7),
                reasons,
                indicators_used,
                now,
                &self.version,
            ));
        }
        if atr_ratio >= t.high_volatility_atr_ratio {
            reasons.push(Reason::new(
                "ATR/price ratio above high-volatility threshold",
            ));
            return Ok(build(
                MarketRegime::HighVolatility,
                dec!(0.65),
                reasons,
                indicators_used,
                now,
                &self.version,
            ));
        }
        if atr_ratio <= t.low_volatility_atr_ratio {
            reasons.push(Reason::new(
                "ATR/price ratio below low-volatility threshold",
            ));
            return Ok(build(
                MarketRegime::LowVolatility,
                dec!(0.6),
                reasons,
                indicators_used,
                now,
                &self.version,
            ));
        }
        if ema20_last > ema50_last && ema20_slope > Decimal::ZERO && momentum_last > Decimal::ZERO {
            reasons.push(Reason::new(
                "EMA20 above EMA50 with positive slope and momentum",
            ));
            return Ok(build(
                MarketRegime::TrendingUp,
                dec!(0.7),
                reasons,
                indicators_used,
                now,
                &self.version,
            ));
        }
        if ema20_last < ema50_last && ema20_slope < Decimal::ZERO && momentum_last < Decimal::ZERO {
            reasons.push(Reason::new(
                "EMA20 below EMA50 with negative slope and momentum",
            ));
            return Ok(build(
                MarketRegime::TrendingDown,
                dec!(0.7),
                reasons,
                indicators_used,
                now,
                &self.version,
            ));
        }
        reasons.push(Reason::new(
            "no dominant trend or volatility signal — range-bound",
        ));
        Ok(build(
            MarketRegime::Ranging,
            dec!(0.5),
            reasons,
            indicators_used,
            now,
            &self.version,
        ))
    }
}

fn build(
    regime: MarketRegime,
    confidence: Decimal,
    reasons: Vec<Reason>,
    indicators_used: Vec<String>,
    now: Timestamp,
    version: &str,
) -> RegimeDetection {
    RegimeDetection {
        regime,
        confidence: Confidence::new(confidence).unwrap_or_else(|_| Confidence::zero()),
        reasons,
        indicators_used,
        created_at: now,
        valid_until: now,
        detector_version: version.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::market::{Symbol, Timeframe};
    use crate::domain::shared::{Price, Quantity};

    fn candle(minute: i64, close: Decimal, volume: Decimal) -> Candle {
        let open_time = Timestamp::new(chrono::DateTime::from_timestamp(minute * 60, 0).unwrap());
        let close_time =
            Timestamp::new(chrono::DateTime::from_timestamp((minute + 1) * 60, 0).unwrap());
        Candle::new(
            Symbol::new("BTCUSDT").unwrap(),
            Timeframe::M1,
            open_time,
            close_time,
            Price::new(close).unwrap(),
            Price::new(close + dec!(2)).unwrap(),
            Price::new((close - dec!(2)).max(dec!(0.01))).unwrap(),
            Price::new(close).unwrap(),
            Quantity::new(volume).unwrap(),
            true,
        )
        .unwrap()
    }

    #[test]
    fn rejects_insufficient_candles() {
        let candles = vec![candle(0, dec!(100), dec!(10))];
        let detector = DefaultRegimeDetector::default();
        assert!(detector.detect(&candles, None).is_err());
    }

    #[test]
    fn steady_uptrend_is_classified_as_trending_up() {
        let candles: Vec<Candle> = (0..80)
            .map(|i| candle(i, dec!(100) + Decimal::from(i), dec!(10)))
            .collect();
        let detector = DefaultRegimeDetector::default();
        let detection = detector.detect(&candles, None).unwrap();
        assert_eq!(detection.regime, MarketRegime::TrendingUp);
    }

    #[test]
    fn flat_low_volatility_series_is_not_trending_up() {
        let candles: Vec<Candle> = (0..80).map(|i| candle(i, dec!(100), dec!(10))).collect();
        let detector = DefaultRegimeDetector::default();
        let detection = detector.detect(&candles, None).unwrap();
        assert_ne!(detection.regime, MarketRegime::TrendingUp);
    }

    #[test]
    fn high_severity_news_overrides_price_action() {
        let candles: Vec<Candle> = (0..80)
            .map(|i| candle(i, dec!(100) + Decimal::from(i), dec!(10)))
            .collect();
        let news = NewsContext::new(
            "regulatory_action",
            crate::domain::event::NewsDirection::Bearish,
            NewsSeverity::Critical,
            Confidence::new(dec!(0.9)).unwrap(),
            vec![Symbol::new("BTCUSDT").unwrap()],
            "reduce_exposure",
            3,
            true,
        );
        let detector = DefaultRegimeDetector::default();
        let detection = detector.detect(&candles, Some(&news)).unwrap();
        assert_eq!(detection.regime, MarketRegime::NewsEvent);
    }
}
