use rust_decimal::Decimal;
use rust_decimal_macros::dec;

use crate::domain::indicator::{Adx, Ema, Indicator};
use crate::domain::market::MarketRegime;
use crate::domain::services::{StopCalculator, StopContext, TargetCalculator, TargetContext};
use crate::domain::signal::{ActionableSide, Confidence, EntryPrice, Reason, SignalAction};

use super::context::StrategyContext;
use super::result::StrategyResult;
use super::strategy::{StrategyError, StrategyName, StrategyVersion, TradingStrategy};

/// Requires full EMA20 > EMA50 > EMA200 alignment (or the mirror for a
/// downtrend) plus ADX above a strength threshold — a stricter,
/// longer-horizon cousin of `MomentumStrategy`.
pub struct TrendFollowingStrategy {
    name: StrategyName,
    version: StrategyVersion,
    ema_fast: usize,
    ema_mid: usize,
    ema_slow: usize,
    adx_period: usize,
    adx_threshold: Decimal,
    compatible_regimes: Vec<MarketRegime>,
    stop_calculator: Box<dyn StopCalculator>,
    target_calculator: Box<dyn TargetCalculator>,
}

impl TrendFollowingStrategy {
    pub fn new(
        stop_calculator: Box<dyn StopCalculator>,
        target_calculator: Box<dyn TargetCalculator>,
    ) -> Self {
        Self {
            #[allow(clippy::unwrap_used)]
            name: StrategyName::new("trend_following").unwrap(),
            #[allow(clippy::unwrap_used)]
            version: StrategyVersion::new("1.0.0").unwrap(),
            ema_fast: 20,
            ema_mid: 50,
            ema_slow: 200,
            adx_period: 14,
            adx_threshold: dec!(20),
            compatible_regimes: vec![MarketRegime::TrendingUp, MarketRegime::TrendingDown],
            stop_calculator,
            target_calculator,
        }
    }
}

impl TradingStrategy for TrendFollowingStrategy {
    fn name(&self) -> &StrategyName {
        &self.name
    }
    fn version(&self) -> &StrategyVersion {
        &self.version
    }
    fn minimum_candles(&self) -> usize {
        self.ema_slow + 2 * self.adx_period
    }
    fn compatible_regimes(&self) -> &[MarketRegime] {
        &self.compatible_regimes
    }

    fn evaluate(&self, context: &StrategyContext) -> Result<StrategyResult, StrategyError> {
        let candles = context.snapshot.candles;
        if candles.len() < self.minimum_candles() {
            return Err(StrategyError::InsufficientCandles {
                name: self.name.to_string(),
                minimum: self.minimum_candles(),
                found: candles.len(),
            });
        }
        if !context
            .snapshot
            .regime
            .compatible_with(&self.compatible_regimes)
        {
            return Ok(StrategyResult::hold(
                Confidence::zero(),
                vec![Reason::new(format!(
                    "regime {} not compatible with trend following strategy",
                    context.snapshot.regime
                ))],
            ));
        }

        let ema_fast = Ema::new(self.ema_fast)
            .map_err(|source| StrategyError::Indicator {
                name: self.name.to_string(),
                source,
            })?
            .compute(candles)
            .map_err(|source| StrategyError::Indicator {
                name: self.name.to_string(),
                source,
            })?;
        let ema_mid = Ema::new(self.ema_mid)
            .map_err(|source| StrategyError::Indicator {
                name: self.name.to_string(),
                source,
            })?
            .compute(candles)
            .map_err(|source| StrategyError::Indicator {
                name: self.name.to_string(),
                source,
            })?;
        let ema_slow = Ema::new(self.ema_slow)
            .map_err(|source| StrategyError::Indicator {
                name: self.name.to_string(),
                source,
            })?
            .compute(candles)
            .map_err(|source| StrategyError::Indicator {
                name: self.name.to_string(),
                source,
            })?;
        let adx = Adx::new(self.adx_period)
            .map_err(|source| StrategyError::Indicator {
                name: self.name.to_string(),
                source,
            })?
            .compute(candles)
            .map_err(|source| StrategyError::Indicator {
                name: self.name.to_string(),
                source,
            })?;

        let (Some(&fast), Some(&mid), Some(&slow), Some(&adx_last)) =
            (ema_fast.last(), ema_mid.last(), ema_slow.last(), adx.last())
        else {
            return Ok(StrategyResult::hold(
                Confidence::zero(),
                vec![Reason::new("indicators not yet warmed up")],
            ));
        };

        // Overridable per-request — see `MomentumStrategy::evaluate`.
        let adx_threshold = context.params.get_or("adx_threshold", self.adx_threshold);
        let strong_trend = adx_last >= adx_threshold;
        let side = if fast > mid && mid > slow && strong_trend {
            Some(ActionableSide::Buy)
        } else if fast < mid && mid < slow && strong_trend {
            Some(ActionableSide::Sell)
        } else {
            None
        };

        let Some(side) = side else {
            return Ok(StrategyResult::hold(
                Confidence::new(dec!(0.3)).unwrap_or_else(|_| Confidence::zero()),
                vec![Reason::new(
                    "EMA stack not fully aligned or ADX below strength threshold",
                )],
            ));
        };

        #[allow(clippy::indexing_slicing)]
        let last_candle = &candles[candles.len() - 1];
        let entry = EntryPrice::new(last_candle.close());
        let raw_confidence = (adx_last / dec!(100)).min(Decimal::ONE).max(dec!(0.4));
        let confidence = Confidence::new(raw_confidence).unwrap_or_else(|_| Confidence::zero());

        let stop = self
            .stop_calculator
            .calculate(&StopContext {
                candles,
                side,
                entry,
            })
            .map_err(|err| StrategyError::StopCalculation {
                name: self.name.to_string(),
                reason: err.to_string(),
            })?;
        let target = self
            .target_calculator
            .calculate(&TargetContext {
                candles,
                side,
                entry,
                stop,
            })
            .map_err(|err| StrategyError::TargetCalculation {
                name: self.name.to_string(),
                reason: err.to_string(),
            })?;

        Ok(StrategyResult {
            action: SignalAction::from(side),
            entry: Some(entry),
            stop: Some(stop),
            target: Some(target),
            confidence,
            reasons: vec![Reason::new(format!(
                "EMA{}/EMA{}/EMA{} aligned, ADX {adx_last:.1}",
                self.ema_fast, self.ema_mid, self.ema_slow
            ))],
            indicators_used: vec![
                "ema_fast".to_string(),
                "ema_mid".to_string(),
                "ema_slow".to_string(),
                "adx".to_string(),
            ],
            regime_compatible: true,
        })
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;

    use super::*;
    use crate::domain::market::{
        Candle, MarketDataQualityReport, MarketSnapshot, QualityIssue, Symbol, Timeframe,
    };
    use crate::domain::services::{AtrStop, RiskRewardTarget};
    use crate::domain::shared::{Percentage, Price, Quantity, Timestamp};
    use crate::domain::strategy::StrategyParams;

    fn candle(minute: i64, close: Decimal) -> Candle {
        let open_time = Timestamp::new(chrono::DateTime::from_timestamp(minute * 60, 0).unwrap());
        let close_time =
            Timestamp::new(chrono::DateTime::from_timestamp((minute + 1) * 60, 0).unwrap());
        Candle::new(
            Symbol::new("BTCUSDT").unwrap(),
            Timeframe::M1,
            open_time,
            close_time,
            Price::new(close).unwrap(),
            Price::new(close + dec!(3)).unwrap(),
            Price::new((close - dec!(3)).max(dec!(0.01))).unwrap(),
            Price::new(close).unwrap(),
            Quantity::new(dec!(10)).unwrap(),
            true,
        )
        .unwrap()
    }

    fn empty_quality_report() -> MarketDataQualityReport {
        MarketDataQualityReport {
            total_candles: 0,
            valid_candles: 0,
            duplicate_candles: 0,
            gap_count: 0,
            out_of_order_candles: 0,
            stale_candles: 0,
            incomplete_candles: 0,
            quality_score: Percentage::new(Decimal::ONE),
            warnings: Vec::<QualityIssue>::new(),
        }
    }

    fn strategy() -> TrendFollowingStrategy {
        TrendFollowingStrategy::new(
            Box::new(AtrStop {
                period: 14,
                multiplier: dec!(2),
            }),
            Box::new(RiskRewardTarget { ratio: dec!(2) }),
        )
    }

    #[test]
    fn insufficient_candles_is_an_error() {
        let candles: Vec<Candle> = (0..10).map(|i| candle(i, dec!(100))).collect();
        let snapshot = MarketSnapshot {
            candles: &candles,
            quality: empty_quality_report(),
            regime: MarketRegime::TrendingUp,
            order_book: None,
            funding: None,
            open_interest: None,
        };
        let params = StrategyParams::default();
        let ctx = StrategyContext {
            snapshot: &snapshot,
            recent_events: &[],
            params: &params,
        };
        assert!(strategy().evaluate(&ctx).is_err());
    }

    #[test]
    fn strong_sustained_uptrend_produces_buy() {
        let candles: Vec<Candle> = (0..350)
            .map(|i| candle(i, dec!(100) + Decimal::from(i) * dec!(0.5)))
            .collect();
        let snapshot = MarketSnapshot {
            candles: &candles,
            quality: empty_quality_report(),
            regime: MarketRegime::TrendingUp,
            order_book: None,
            funding: None,
            open_interest: None,
        };
        let params = StrategyParams::default();
        let ctx = StrategyContext {
            snapshot: &snapshot,
            recent_events: &[],
            params: &params,
        };
        let result = strategy().evaluate(&ctx).unwrap();
        assert_eq!(result.action, SignalAction::Buy);
    }
}
