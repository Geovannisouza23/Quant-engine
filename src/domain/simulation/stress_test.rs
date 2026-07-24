use rust_decimal::Decimal;

use crate::domain::backtest::Trade;
use crate::domain::shared::Percentage;

/// A named, deterministic adverse scenario — unlike `monte_carlo`'s
/// randomized perturbation, a stress test asks "what if this *specific*,
/// fixed adverse condition had held for the whole backtest," reusing the
/// same adverse-only perturbation shape.
#[derive(Debug, Clone, Copy)]
pub enum StressScenario {
    /// Every fill loses an additional fixed fraction of notional to
    /// slippage.
    SlippageSpike { extra_slippage: Percentage },
    /// Every fill pays an additional fixed fraction of notional in fees.
    FeeIncrease { extra_fee: Percentage },
    /// Simulates reduced liquidity: a fixed fraction of trades never
    /// fill at all (dropped, not perturbed).
    LiquidityCrunch { drop_fraction: Percentage },
}

/// Applies `scenario` to every trade, returning an adjusted copy —
/// `trades` itself is never mutated. `LiquidityCrunch` drops the tail
/// `drop_fraction` of trades (deterministically, by position, not
/// randomly) rather than perturbing their P&L.
pub fn apply_stress_scenario(trades: &[Trade], scenario: StressScenario) -> Vec<Trade> {
    match scenario {
        StressScenario::SlippageSpike { extra_slippage } => trades
            .iter()
            .map(|t| {
                let notional = t.entry_price.value() * t.quantity.value();
                let extra = notional * extra_slippage.value();
                let mut adjusted = *t;
                adjusted.slippage += extra;
                adjusted.pnl -= extra;
                adjusted
            })
            .collect(),
        StressScenario::FeeIncrease { extra_fee } => trades
            .iter()
            .map(|t| {
                let notional = t.entry_price.value() * t.quantity.value();
                let extra = notional * extra_fee.value();
                let mut adjusted = *t;
                adjusted.fees += extra;
                adjusted.pnl -= extra;
                adjusted
            })
            .collect(),
        StressScenario::LiquidityCrunch { drop_fraction } => {
            let keep = Decimal::ONE - drop_fraction.value().min(Decimal::ONE);
            let keep_count = (Decimal::from(trades.len()) * keep)
                .round()
                .to_string()
                .parse::<usize>()
                .unwrap_or(0)
                .min(trades.len());
            trades.iter().take(keep_count).copied().collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;

    use super::*;
    use crate::domain::backtest::ExitReason;
    use crate::domain::shared::{Price, Quantity, Timestamp};
    use crate::domain::signal::ActionableSide;

    fn trade(pnl: Decimal) -> Trade {
        Trade {
            side: ActionableSide::Buy,
            entry_price: Price::new(dec!(100)).unwrap(),
            exit_price: Price::new(dec!(100) + pnl).unwrap(),
            quantity: Quantity::new(dec!(1)).unwrap(),
            entered_at: Timestamp::now(),
            exited_at: Timestamp::now(),
            pnl,
            fees: Decimal::ZERO,
            slippage: Decimal::ZERO,
            exit_reason: ExitReason::Target,
            mfe: Decimal::ZERO,
            mae: Decimal::ZERO,
        }
    }

    #[test]
    fn slippage_spike_never_improves_pnl() {
        let trades = vec![trade(dec!(10)), trade(dec!(-5))];
        let adjusted = apply_stress_scenario(
            &trades,
            StressScenario::SlippageSpike {
                extra_slippage: Percentage::new(dec!(0.01)),
            },
        );
        for (original, stressed) in trades.iter().zip(adjusted.iter()) {
            assert!(stressed.pnl <= original.pnl);
        }
    }

    #[test]
    fn liquidity_crunch_only_removes_trades_never_adds() {
        let trades = vec![
            trade(dec!(10)),
            trade(dec!(-5)),
            trade(dec!(3)),
            trade(dec!(8)),
        ];
        let adjusted = apply_stress_scenario(
            &trades,
            StressScenario::LiquidityCrunch {
                drop_fraction: Percentage::new(dec!(0.5)),
            },
        );
        assert!(adjusted.len() <= trades.len());
    }
}
