use std::sync::Arc;

use rust_decimal::Decimal;

use crate::domain::market::MarketRegime;
use crate::domain::services::{WeightedVote, combine};
use crate::domain::signal::{Confidence, Reason, SignalAction};

use super::context::StrategyContext;
use super::result::StrategyResult;
use super::strategy::{StrategyError, StrategyName, StrategyVersion, TradingStrategy};

/// One strategy's fixed share of the ensemble vote. Kept in a `Vec` (see
/// `EnsembleStrategy::members`), never a `HashMap` — the combination must
/// be reproducible for the exact same input, and iterating a `Vec` in
/// insertion order is what makes that guarantee straightforward.
pub struct WeightedStrategy {
    pub strategy: Arc<dyn TradingStrategy>,
    pub weight: Decimal,
}

/// Combines multiple `TradingStrategy`s via `domain::services::signal_combiner`.
/// A member strategy that errors (e.g. insufficient data for its own,
/// stricter minimum) simply abstains — it does not fail the whole
/// ensemble evaluation, unless *every* member abstains, in which case the
/// ensemble itself holds.
pub struct EnsembleStrategy {
    name: StrategyName,
    version: StrategyVersion,
    members: Vec<WeightedStrategy>,
    min_confidence: Confidence,
    max_divergence: Decimal,
}

impl EnsembleStrategy {
    pub fn new(
        members: Vec<WeightedStrategy>,
        min_confidence: Confidence,
        max_divergence: Decimal,
    ) -> Self {
        Self {
            #[allow(clippy::unwrap_used)]
            name: StrategyName::new("ensemble").unwrap(),
            #[allow(clippy::unwrap_used)]
            version: StrategyVersion::new("1.0.0").unwrap(),
            members,
            min_confidence,
            max_divergence,
        }
    }
}

impl TradingStrategy for EnsembleStrategy {
    fn name(&self) -> &StrategyName {
        &self.name
    }
    fn version(&self) -> &StrategyVersion {
        &self.version
    }
    fn minimum_candles(&self) -> usize {
        self.members
            .iter()
            .map(|m| m.strategy.minimum_candles())
            .min()
            .unwrap_or(0)
    }
    fn compatible_regimes(&self) -> &[MarketRegime] {
        // Empty means "compatible with every regime" per
        // `MarketRegime::compatible_with` — the ensemble itself imposes
        // no regime filter; each member already applies its own via
        // `StrategyResult::hold` when incompatible, and that shows up as
        // a Hold vote rather than an abstention.
        &[]
    }

    fn evaluate(&self, context: &StrategyContext) -> Result<StrategyResult, StrategyError> {
        let mut votes = Vec::with_capacity(self.members.len());
        let mut contributions: Vec<(SignalAction, &WeightedStrategy, StrategyResult)> = Vec::new();

        for member in &self.members {
            match member.strategy.evaluate(context) {
                Ok(result) => {
                    votes.push(WeightedVote {
                        action: result.action,
                        confidence: result.confidence,
                        weight: member.weight,
                        veto: false,
                        reasons: result.reasons.clone(),
                    });
                    contributions.push((result.action, member, result));
                }
                Err(_) => continue, // this member abstains; does not fail the ensemble
            }
        }

        if votes.is_empty() {
            return Ok(StrategyResult::hold(
                Confidence::zero(),
                vec![Reason::new("no member strategy produced a result")],
            ));
        }

        let combined = combine(&votes, self.min_confidence, self.max_divergence);

        if !combined.action.eq(&SignalAction::Hold) {
            // Deterministic tie-break: highest weight first, then
            // insertion order (`max_by_key` over a `Vec` returns the
            // *last* maximum on ties, so reverse-stable-sort instead to
            // keep the *first* highest-weight contributor).
            let mut matching: Vec<&(SignalAction, &WeightedStrategy, StrategyResult)> =
                contributions
                    .iter()
                    .filter(|(action, _, _)| *action == combined.action)
                    .collect();
            matching.sort_by_key(|entry| std::cmp::Reverse(entry.1.weight));

            if let Some((_, _, best)) = matching.into_iter().next() {
                let indicators_used: Vec<String> = contributions
                    .iter()
                    .filter(|(a, _, _)| *a == combined.action)
                    .flat_map(|(_, _, r)| r.indicators_used.clone())
                    .collect();
                return Ok(StrategyResult {
                    action: combined.action,
                    entry: best.entry,
                    stop: best.stop,
                    target: best.target,
                    confidence: combined.confidence,
                    reasons: combined.reasons,
                    indicators_used,
                    regime_compatible: true,
                });
            }
        }

        Ok(StrategyResult::hold(combined.confidence, combined.reasons))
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
    use crate::domain::strategy::momentum::MomentumStrategy;
    use crate::domain::strategy::trend_following::TrendFollowingStrategy;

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

    #[test]
    fn agreeing_members_produce_a_buy() {
        let momentum: Arc<dyn TradingStrategy> = Arc::new(MomentumStrategy::new(
            Box::new(AtrStop {
                period: 14,
                multiplier: dec!(2),
            }),
            Box::new(RiskRewardTarget { ratio: dec!(2) }),
        ));
        let trend: Arc<dyn TradingStrategy> = Arc::new(TrendFollowingStrategy::new(
            Box::new(AtrStop {
                period: 14,
                multiplier: dec!(2),
            }),
            Box::new(RiskRewardTarget { ratio: dec!(2) }),
        ));
        let ensemble = EnsembleStrategy::new(
            vec![
                WeightedStrategy {
                    strategy: momentum,
                    weight: dec!(0.4),
                },
                WeightedStrategy {
                    strategy: trend,
                    weight: dec!(0.6),
                },
            ],
            Confidence::new(dec!(0.2)).unwrap(),
            dec!(0.9),
        );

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
        let result = ensemble.evaluate(&ctx).unwrap();
        assert_eq!(result.action, SignalAction::Buy);
        assert!(result.entry.is_some());
    }

    #[test]
    fn no_members_yields_hold() {
        let ensemble =
            EnsembleStrategy::new(vec![], Confidence::new(dec!(0.2)).unwrap(), dec!(0.9));
        let candles: Vec<Candle> = (0..5).map(|i| candle(i, dec!(100))).collect();
        let snapshot = MarketSnapshot {
            candles: &candles,
            quality: empty_quality_report(),
            regime: MarketRegime::Unknown,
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
        let result = ensemble.evaluate(&ctx).unwrap();
        assert_eq!(result.action, SignalAction::Hold);
    }
}
