use rust_decimal::Decimal;
use rust_decimal_macros::dec;

use crate::domain::indicator::{HighestHigh, Indicator, LowestLow, volume_ratio};
use crate::domain::market::MarketRegime;
use crate::domain::services::{StopCalculator, StopContext, TargetCalculator, TargetContext};
use crate::domain::signal::{ActionableSide, Confidence, EntryPrice, Reason, SignalAction};

use super::context::StrategyContext;
use super::result::StrategyResult;
use super::strategy::{StrategyError, StrategyName, StrategyVersion, TradingStrategy};

/// Buys when price clears the recent highest high (or sells below the
/// recent lowest low) on above-average volume — a confirmed breakout,
/// not just a new extreme on thin volume.
pub struct BreakoutStrategy {
    name: StrategyName,
    version: StrategyVersion,
    lookback: usize,
    volume_confirmation_ratio: Decimal,
    compatible_regimes: Vec<MarketRegime>,
    stop_calculator: Box<dyn StopCalculator>,
    target_calculator: Box<dyn TargetCalculator>,
}

impl BreakoutStrategy {
    pub fn new(
        stop_calculator: Box<dyn StopCalculator>,
        target_calculator: Box<dyn TargetCalculator>,
    ) -> Self {
        Self {
            #[allow(clippy::unwrap_used)]
            name: StrategyName::new("breakout").unwrap(),
            #[allow(clippy::unwrap_used)]
            version: StrategyVersion::new("1.0.0").unwrap(),
            lookback: 20,
            volume_confirmation_ratio: dec!(1.5),
            compatible_regimes: vec![MarketRegime::Breakout, MarketRegime::HighVolatility],
            stop_calculator,
            target_calculator,
        }
    }
}

impl TradingStrategy for BreakoutStrategy {
    fn name(&self) -> &StrategyName {
        &self.name
    }
    fn version(&self) -> &StrategyVersion {
        &self.version
    }
    fn minimum_candles(&self) -> usize {
        self.lookback + 1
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
                    "regime {} not compatible with breakout strategy",
                    context.snapshot.regime
                ))],
            ));
        }

        // Evaluate the breakout against the window *excluding* the
        // current candle, so "breaking the high" is measured against
        // prior structure, not against itself.
        #[allow(clippy::indexing_slicing)]
        let prior = &candles[..candles.len() - 1];
        let highest_high = HighestHigh::new(self.lookback)
            .map_err(|source| StrategyError::Indicator {
                name: self.name.to_string(),
                source,
            })?
            .compute(prior)
            .map_err(|source| StrategyError::Indicator {
                name: self.name.to_string(),
                source,
            })?;
        let lowest_low = LowestLow::new(self.lookback)
            .map_err(|source| StrategyError::Indicator {
                name: self.name.to_string(),
                source,
            })?
            .compute(prior)
            .map_err(|source| StrategyError::Indicator {
                name: self.name.to_string(),
                source,
            })?;

        let (Some(&hh), Some(&ll)) = (highest_high.last(), lowest_low.last()) else {
            return Ok(StrategyResult::hold(
                Confidence::zero(),
                vec![Reason::new("indicators not yet warmed up")],
            ));
        };

        #[allow(clippy::indexing_slicing)]
        let last_candle = &candles[candles.len() - 1];
        let close = last_candle.close().value();
        // Overridable per-request, e.g. by `RunOptimization`'s search
        // space — see the identical pattern/rationale in
        // `MomentumStrategy::evaluate`.
        let volume_confirmation_ratio = context
            .params
            .get_or("volume_confirmation_ratio", self.volume_confirmation_ratio);
        let volume_confirmed = volume_ratio(candles, self.lookback)
            .map(|r| r >= volume_confirmation_ratio)
            .unwrap_or(false);

        let side = if close > hh && volume_confirmed {
            Some(ActionableSide::Buy)
        } else if close < ll && volume_confirmed {
            Some(ActionableSide::Sell)
        } else {
            None
        };

        let Some(side) = side else {
            let reason = if !volume_confirmed {
                "no volume confirmation for a breakout"
            } else {
                "price has not cleared the recent range"
            };
            return Ok(StrategyResult::hold(
                Confidence::new(dec!(0.3)).unwrap_or_else(|_| Confidence::zero()),
                vec![Reason::new(reason)],
            ));
        };

        let entry = EntryPrice::new(last_candle.close());
        let range = (hh - ll).max(Decimal::ONE);
        let breakout_extent = match side {
            ActionableSide::Buy => close - hh,
            ActionableSide::Sell => ll - close,
        };
        let raw_confidence = (breakout_extent / range).min(Decimal::ONE).max(dec!(0.4));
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
                "volume-confirmed breakout of {}-candle range",
                self.lookback
            ))],
            indicators_used: vec![
                "highest_high".to_string(),
                "lowest_low".to_string(),
                "volume_ratio".to_string(),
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
            Price::new(close + dec!(1)).unwrap(),
            Price::new((close - dec!(1)).max(dec!(0.01))).unwrap(),
            Price::new(close).unwrap(),
            Quantity::new(volume).unwrap(),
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

    fn strategy() -> BreakoutStrategy {
        BreakoutStrategy::new(
            Box::new(AtrStop {
                period: 14,
                multiplier: dec!(2),
            }),
            Box::new(RiskRewardTarget { ratio: dec!(2) }),
        )
    }

    #[test]
    fn confirmed_upside_breakout_produces_buy() {
        let mut candles: Vec<Candle> = (0..20).map(|i| candle(i, dec!(100), dec!(10))).collect();
        candles.push(candle(20, dec!(120), dec!(50))); // breaks range with volume spike
        let snapshot = MarketSnapshot {
            candles: &candles,
            quality: empty_quality_report(),
            regime: MarketRegime::Breakout,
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

    #[test]
    fn breakout_without_volume_confirmation_holds() {
        let mut candles: Vec<Candle> = (0..20).map(|i| candle(i, dec!(100), dec!(10))).collect();
        candles.push(candle(20, dec!(120), dec!(10))); // breaks range, no volume
        let snapshot = MarketSnapshot {
            candles: &candles,
            quality: empty_quality_report(),
            regime: MarketRegime::Breakout,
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
}
