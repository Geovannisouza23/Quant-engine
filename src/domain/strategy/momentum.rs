use rust_decimal::Decimal;
use rust_decimal_macros::dec;

use crate::domain::indicator::{Ema, Indicator, RateOfChange};
use crate::domain::market::MarketRegime;
use crate::domain::services::{StopCalculator, StopContext, TargetCalculator, TargetContext};
use crate::domain::signal::{ActionableSide, Confidence, EntryPrice, Reason, SignalAction};

use super::context::StrategyContext;
use super::result::StrategyResult;
use super::strategy::{StrategyError, StrategyName, StrategyVersion, TradingStrategy};

/// Buys/sells in the direction of recent price momentum, confirmed by
/// EMA20 vs EMA50 alignment. Compatible with trending and breakout
/// regimes — abstains (Hold) outside of them.
pub struct MomentumStrategy {
    name: StrategyName,
    version: StrategyVersion,
    roc_period: usize,
    ema_fast: usize,
    ema_slow: usize,
    roc_threshold: Decimal,
    compatible_regimes: Vec<MarketRegime>,
    stop_calculator: Box<dyn StopCalculator>,
    target_calculator: Box<dyn TargetCalculator>,
}

impl MomentumStrategy {
    pub fn new(
        stop_calculator: Box<dyn StopCalculator>,
        target_calculator: Box<dyn TargetCalculator>,
    ) -> Self {
        Self {
            // Unwrap is safe: fixed, known-valid literals, not caller input.
            #[allow(clippy::unwrap_used)]
            name: StrategyName::new("momentum").unwrap(),
            #[allow(clippy::unwrap_used)]
            version: StrategyVersion::new("1.0.0").unwrap(),
            roc_period: 10,
            ema_fast: 20,
            ema_slow: 50,
            roc_threshold: dec!(1.0), // percent
            compatible_regimes: vec![
                MarketRegime::TrendingUp,
                MarketRegime::TrendingDown,
                MarketRegime::Breakout,
            ],
            stop_calculator,
            target_calculator,
        }
    }
}

impl TradingStrategy for MomentumStrategy {
    fn name(&self) -> &StrategyName {
        &self.name
    }
    fn version(&self) -> &StrategyVersion {
        &self.version
    }
    fn minimum_candles(&self) -> usize {
        self.ema_slow + 1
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
                    "regime {} not compatible with momentum strategy",
                    context.snapshot.regime
                ))],
            ));
        }

        let roc = RateOfChange::new(self.roc_period)
            .map_err(|source| StrategyError::Indicator {
                name: self.name.to_string(),
                source,
            })?
            .compute(candles)
            .map_err(|source| StrategyError::Indicator {
                name: self.name.to_string(),
                source,
            })?;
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

        let (Some(&last_roc), Some(&last_fast), Some(&last_slow)) =
            (roc.last(), ema_fast.last(), ema_slow.last())
        else {
            return Ok(StrategyResult::hold(
                Confidence::zero(),
                vec![Reason::new("indicators not yet warmed up")],
            ));
        };

        // `roc_threshold` is overridable per-request via
        // `StrategyContext::params` (e.g. `RunOptimization`'s search
        // space sweeping it) — every other structural parameter
        // (indicator periods) stays fixed at construction, since varying
        // them would also change `minimum_candles()`, which callers rely
        // on *before* a `StrategyContext` exists.
        let roc_threshold = context.params.get_or("roc_threshold", self.roc_threshold);

        let side = if last_roc >= roc_threshold && last_fast > last_slow {
            Some(ActionableSide::Buy)
        } else if last_roc <= -roc_threshold && last_fast < last_slow {
            Some(ActionableSide::Sell)
        } else {
            None
        };

        let Some(side) = side else {
            return Ok(StrategyResult::hold(
                Confidence::new(dec!(0.3)).unwrap_or_else(|_| Confidence::zero()),
                vec![Reason::new(
                    "momentum below threshold or EMA alignment disagrees",
                )],
            ));
        };

        #[allow(clippy::indexing_slicing)]
        let last_candle = &candles[candles.len() - 1];
        let entry = EntryPrice::new(last_candle.close());

        // Confidence scales with |ROC| relative to threshold, capped at 1.
        let magnitude =
            crate::domain::shared::checked_div(last_roc.abs(), roc_threshold.max(Decimal::ONE))
                .unwrap_or(Decimal::ZERO)
                .min(dec!(3));
        let raw_confidence = crate::domain::shared::checked_div(magnitude, dec!(3))
            .unwrap_or(Decimal::ZERO)
            .min(Decimal::ONE)
            .max(Decimal::ZERO);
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
                "rate of change {last_roc:.2}% with EMA{}/EMA{} confirmation",
                self.ema_fast, self.ema_slow
            ))],
            indicators_used: vec![
                "rate_of_change".to_string(),
                "ema_fast".to_string(),
                "ema_slow".to_string(),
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
            Price::new(close + dec!(5)).unwrap(),
            Price::new((close - dec!(5)).max(dec!(0.01))).unwrap(),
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

    fn strategy() -> MomentumStrategy {
        MomentumStrategy::new(
            Box::new(AtrStop {
                period: 14,
                multiplier: dec!(2),
            }),
            Box::new(RiskRewardTarget { ratio: dec!(2) }),
        )
    }

    #[test]
    fn strong_uptrend_produces_buy() {
        let candles: Vec<Candle> = (0..60)
            .map(|i| candle(i, dec!(100) + Decimal::from(i)))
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
        assert!(result.entry.is_some());
    }

    #[test]
    fn incompatible_regime_yields_hold() {
        let candles: Vec<Candle> = (0..60)
            .map(|i| candle(i, dec!(100) + Decimal::from(i)))
            .collect();
        let snapshot = MarketSnapshot {
            candles: &candles,
            quality: empty_quality_report(),
            regime: MarketRegime::Ranging,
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
        assert_eq!(result.action, SignalAction::Hold);
    }

    #[test]
    fn insufficient_candles_is_an_error() {
        let candles: Vec<Candle> = (0..3).map(|i| candle(i, dec!(100))).collect();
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
}
