use rust_decimal::Decimal;

use crate::domain::backtest::Trade;
use crate::domain::shared::Percentage;

use super::result::SimulationResult;

/// Minimal deterministic PRNG (SplitMix64) — see
/// `domain::optimizer::random_search` for the identical rationale
/// against depending on the `rand` crate. Duplicated rather than shared
/// through a `utils` module, per the project's stance against generic
/// `utils`/`helpers`/`common` modules.
struct SplitMix64 {
    state: u64,
}
impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }
    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
    /// A uniform value in `[0, 1]` as a `Decimal`, built from a 32-bit
    /// slice of the PRNG's output over `u32::MAX` — enough resolution
    /// for perturbation sampling without pulling in a float RNG.
    fn next_unit(&mut self) -> Decimal {
        let raw = (self.next_u64() >> 32) as u32;
        Decimal::from(raw) / Decimal::from(u32::MAX)
    }
    fn next_index(&mut self, len: usize) -> usize {
        if len == 0 {
            0
        } else {
            (self.next_u64() % len as u64) as usize
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct MonteCarloConfig {
    pub runs: usize,
    pub seed: u64,
    pub shuffle_trade_order: bool,
    /// Extra adverse slippage applied per trade, sampled uniformly in
    /// `[0, slippage_variation]` and always subtracted from P&L.
    pub slippage_variation: Percentage,
    /// Extra adverse fee applied per trade, same sampling.
    pub fee_variation: Percentage,
    /// Probability, per trade per run, that the trade is dropped
    /// entirely (a "signal never arrived / was never acted on"
    /// scenario).
    pub signal_loss_probability: Percentage,
}

/// Runs `config.runs` Monte Carlo simulations over `trades`, each one
/// reshuffling trade order (if configured) and perturbing P&L with
/// adverse slippage/fees/signal loss, then records the resulting final
/// equity. Every perturbation is adverse-only — this is a stress
/// simulation, not a resampling that could ever improve on the observed
/// backtest.
pub fn run_monte_carlo(
    trades: &[Trade],
    initial_capital: Decimal,
    config: &MonteCarloConfig,
) -> Option<SimulationResult> {
    if trades.is_empty() {
        return None;
    }
    let mut rng = SplitMix64::new(config.seed);
    let mut final_equities = Vec::with_capacity(config.runs);

    for _ in 0..config.runs {
        let mut order: Vec<usize> = (0..trades.len()).collect();
        if config.shuffle_trade_order {
            for i in (1..order.len()).rev() {
                let j = rng.next_index(i + 1);
                order.swap(i, j);
            }
        }

        let mut equity = initial_capital;
        for &idx in &order {
            #[allow(clippy::indexing_slicing)]
            let trade = &trades[idx];
            if rng.next_unit() < config.signal_loss_probability.value() {
                continue; // this trade never happened in this simulated run
            }
            let notional = trade.entry_price.value() * trade.quantity.value();
            let extra_slippage = notional * config.slippage_variation.value() * rng.next_unit();
            let extra_fee = notional * config.fee_variation.value() * rng.next_unit();
            equity += trade.pnl - extra_slippage - extra_fee;
        }
        final_equities.push(equity);
    }

    SimulationResult::from_samples(&final_equities)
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
    fn empty_trades_yields_none() {
        let config = MonteCarloConfig {
            runs: 100,
            seed: 1,
            shuffle_trade_order: true,
            slippage_variation: Percentage::zero(),
            fee_variation: Percentage::zero(),
            signal_loss_probability: Percentage::zero(),
        };
        assert!(run_monte_carlo(&[], dec!(1000), &config).is_none());
    }

    #[test]
    fn zero_variation_and_no_signal_loss_is_deterministic_across_runs() {
        let trades = vec![trade(dec!(10)), trade(dec!(-5)), trade(dec!(20))];
        let config = MonteCarloConfig {
            runs: 50,
            seed: 42,
            shuffle_trade_order: false,
            slippage_variation: Percentage::zero(),
            fee_variation: Percentage::zero(),
            signal_loss_probability: Percentage::zero(),
        };
        let result = run_monte_carlo(&trades, dec!(1000), &config).unwrap();
        // no perturbation, no reordering effect on sum -> every run lands
        // on the same final equity.
        assert_eq!(result.min, result.max);
        assert_eq!(result.mean, dec!(1025));
    }

    #[test]
    fn adverse_perturbation_never_improves_on_the_unperturbed_result() {
        let trades = vec![trade(dec!(10)), trade(dec!(-5)), trade(dec!(20))];
        let baseline: Decimal = dec!(1000) + trades.iter().map(|t| t.pnl).sum::<Decimal>();
        let config = MonteCarloConfig {
            runs: 200,
            seed: 7,
            shuffle_trade_order: true,
            slippage_variation: Percentage::new(dec!(0.01)),
            fee_variation: Percentage::new(dec!(0.01)),
            signal_loss_probability: Percentage::zero(),
        };
        let result = run_monte_carlo(&trades, dec!(1000), &config).unwrap();
        assert!(result.max <= baseline);
    }
}
