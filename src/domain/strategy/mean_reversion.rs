use rust_decimal::Decimal;
use rust_decimal_macros::dec;

use crate::domain::indicator::{Bollinger, Indicator, Rsi};
use crate::domain::market::MarketRegime;
use crate::domain::services::{StopCalculator, StopContext, TargetCalculator, TargetContext};
use crate::domain::signal::{ActionableSide, Confidence, EntryPrice, Reason, SignalAction};

use super::context::StrategyContext;
use super::result::StrategyResult;
use super::strategy::{StrategyError, StrategyName, StrategyVersion, TradingStrategy};

/// Buys oversold conditions (low RSI, price near/below the lower
/// Bollinger band) and sells overbought conditions (high RSI, price
/// near/above the upper band) — the opposite regime bias of
/// `TrendFollowingStrategy`/`BreakoutStrategy`.
pub struct MeanReversionStrategy {
    name: StrategyName,
    version: StrategyVersion,
    rsi_period: usize,
    bollinger_period: usize,
    bollinger_multiplier: Decimal,
    oversold_rsi: Decimal,
    overbought_rsi: Decimal,
    compatible_regimes: Vec<MarketRegime>,
    stop_calculator: Box<dyn StopCalculator>,
    target_calculator: Box<dyn TargetCalculator>,
}

impl MeanReversionStrategy {
    pub fn new(
        stop_calculator: Box<dyn StopCalculator>,
        target_calculator: Box<dyn TargetCalculator>,
    ) -> Self {
        Self {
            #[allow(clippy::unwrap_used)]
            name: StrategyName::new("mean_reversion").unwrap(),
            #[allow(clippy::unwrap_used)]
            version: StrategyVersion::new("1.0.0").unwrap(),
            rsi_period: 14,
            bollinger_period: 20,
            bollinger_multiplier: dec!(2),
            oversold_rsi: dec!(30),
            overbought_rsi: dec!(70),
            compatible_regimes: vec![MarketRegime::Ranging, MarketRegime::LowVolatility],
            stop_calculator,
            target_calculator,
        }
    }
}

impl TradingStrategy for MeanReversionStrategy {
    fn name(&self) -> &StrategyName {
        &self.name
    }
    fn version(&self) -> &StrategyVersion {
        &self.version
    }
    fn minimum_candles(&self) -> usize {
        self.bollinger_period.max(self.rsi_period + 1)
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
                    "regime {} not compatible with mean reversion strategy",
                    context.snapshot.regime
                ))],
            ));
        }

        let rsi = Rsi::new(self.rsi_period)
            .map_err(|source| StrategyError::Indicator {
                name: self.name.to_string(),
                source,
            })?
            .compute(candles)
            .map_err(|source| StrategyError::Indicator {
                name: self.name.to_string(),
                source,
            })?;
        let bands = Bollinger::new(self.bollinger_period, self.bollinger_multiplier)
            .map_err(|source| StrategyError::Indicator {
                name: self.name.to_string(),
                source,
            })?
            .compute(candles)
            .map_err(|source| StrategyError::Indicator {
                name: self.name.to_string(),
                source,
            })?;

        let Some(&rsi_last) = rsi.last() else {
            return Ok(StrategyResult::hold(
                Confidence::zero(),
                vec![Reason::new("indicators not yet warmed up")],
            ));
        };
        if bands.middle.is_empty() {
            return Ok(StrategyResult::hold(
                Confidence::zero(),
                vec![Reason::new("indicators not yet warmed up")],
            ));
        }

        #[allow(clippy::indexing_slicing)]
        let last_candle = &candles[candles.len() - 1];
        let close = last_candle.close().value();
        let band_index = bands.middle.len() - 1;
        let position = bands.position_of(band_index, close).unwrap_or(dec!(0.5));

        // Overridable per-request — see `MomentumStrategy::evaluate`.
        let oversold_rsi = context.params.get_or("oversold_rsi", self.oversold_rsi);
        let overbought_rsi = context.params.get_or("overbought_rsi", self.overbought_rsi);

        let side = if rsi_last <= oversold_rsi && position <= dec!(0.2) {
            Some(ActionableSide::Buy)
        } else if rsi_last >= overbought_rsi && position >= dec!(0.8) {
            Some(ActionableSide::Sell)
        } else {
            None
        };

        let Some(side) = side else {
            return Ok(StrategyResult::hold(
                Confidence::new(dec!(0.3)).unwrap_or_else(|_| Confidence::zero()),
                vec![Reason::new("RSI/band position not at an extreme")],
            ));
        };

        let entry = EntryPrice::new(last_candle.close());
        let extremity = match side {
            ActionableSide::Buy => crate::domain::shared::checked_div(
                (oversold_rsi - rsi_last).max(Decimal::ZERO),
                oversold_rsi.max(Decimal::ONE),
            )
            .unwrap_or(Decimal::ZERO),
            ActionableSide::Sell => crate::domain::shared::checked_div(
                (rsi_last - overbought_rsi).max(Decimal::ZERO),
                (dec!(100) - overbought_rsi).max(Decimal::ONE),
            )
            .unwrap_or(Decimal::ZERO),
        };
        let raw_confidence = extremity.min(Decimal::ONE).max(dec!(0.4));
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
                "RSI {rsi_last:.1} at a band extreme (position {position:.2})"
            ))],
            indicators_used: vec!["rsi".to_string(), "bollinger".to_string()],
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
            Price::new(close + dec!(1)).unwrap(),
            Price::new((close - dec!(1)).max(dec!(0.01))).unwrap(),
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

    fn strategy() -> MeanReversionStrategy {
        MeanReversionStrategy::new(
            Box::new(AtrStop {
                period: 14,
                multiplier: dec!(2),
            }),
            Box::new(RiskRewardTarget { ratio: dec!(2) }),
        )
    }

    #[test]
    fn sharp_drop_into_oversold_produces_buy() {
        let mut candles: Vec<Candle> = (0..25).map(|i| candle(i, dec!(100))).collect();
        for i in 0..10 {
            candles.push(candle(25 + i, dec!(100) - Decimal::from(i + 1) * dec!(3)));
        }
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
        assert_eq!(result.action, SignalAction::Buy);
    }

    #[test]
    fn flat_series_holds() {
        let candles: Vec<Candle> = (0..30).map(|i| candle(i, dec!(100))).collect();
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
}
