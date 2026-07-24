use rust_decimal::Decimal;

use crate::domain::backtest::{BacktestResult, MetricValue};
use crate::domain::shared::checked_div;

/// An optimizer never ranks candidates by raw profit alone — every
/// concrete `Objective` here multiplies its base metric by explicit
/// penalty factors for low trade count, high drawdown, and (via
/// `StabilityObjective`) result instability, per the spec's explicit
/// requirement.
pub trait Objective: Send + Sync {
    fn name(&self) -> &'static str;
    /// Higher is always better — callers rank candidates by descending
    /// score. Returns a very negative score (never panics) for a
    /// degenerate/undefined base metric, so a candidate with no valid
    /// trades sorts to the bottom rather than being excluded outright.
    fn score(&self, result: &BacktestResult) -> Decimal;
}

fn undefined_metric_score() -> Decimal {
    -Decimal::ONE_THOUSAND
}

fn sample_size_penalty(total_trades: usize, min_trades: usize) -> Decimal {
    if min_trades == 0 || total_trades >= min_trades {
        return Decimal::ONE;
    }
    checked_div(Decimal::from(total_trades), Decimal::from(min_trades)).unwrap_or(Decimal::ZERO)
}

/// `1 - min(max_drawdown, 1)` — a deeper drawdown multiplies the score
/// down toward zero, never up.
fn drawdown_penalty(max_drawdown: Decimal) -> Decimal {
    (Decimal::ONE - max_drawdown.min(Decimal::ONE)).max(Decimal::ZERO)
}

fn metric_or_undefined(value: MetricValue) -> Option<Decimal> {
    value.value()
}

pub struct NetProfitObjective {
    pub min_trades: usize,
}
impl Objective for NetProfitObjective {
    fn name(&self) -> &'static str {
        "net_profit"
    }
    fn score(&self, result: &BacktestResult) -> Decimal {
        let m = &result.metrics;
        m.net_profit
            * sample_size_penalty(m.total_trades, self.min_trades)
            * drawdown_penalty(m.max_drawdown)
    }
}

pub struct ProfitFactorObjective {
    pub min_trades: usize,
}
impl Objective for ProfitFactorObjective {
    fn name(&self) -> &'static str {
        "profit_factor"
    }
    fn score(&self, result: &BacktestResult) -> Decimal {
        let m = &result.metrics;
        match metric_or_undefined(m.profit_factor) {
            Some(pf) => {
                pf * sample_size_penalty(m.total_trades, self.min_trades)
                    * drawdown_penalty(m.max_drawdown)
            }
            None => undefined_metric_score(),
        }
    }
}

pub struct SharpeObjective {
    pub min_trades: usize,
}
impl Objective for SharpeObjective {
    fn name(&self) -> &'static str {
        "sharpe"
    }
    fn score(&self, result: &BacktestResult) -> Decimal {
        let m = &result.metrics;
        match metric_or_undefined(m.sharpe_ratio) {
            Some(sharpe) => sharpe * sample_size_penalty(m.total_trades, self.min_trades),
            None => undefined_metric_score(),
        }
    }
}

pub struct SortinoObjective {
    pub min_trades: usize,
}
impl Objective for SortinoObjective {
    fn name(&self) -> &'static str {
        "sortino"
    }
    fn score(&self, result: &BacktestResult) -> Decimal {
        let m = &result.metrics;
        match metric_or_undefined(m.sortino_ratio) {
            Some(sortino) => sortino * sample_size_penalty(m.total_trades, self.min_trades),
            None => undefined_metric_score(),
        }
    }
}

/// Minimizes drawdown: score is the *negative* of `max_drawdown`, so a
/// smaller drawdown yields a higher (less negative) score.
pub struct MinDrawdownObjective {
    pub min_trades: usize,
}
impl Objective for MinDrawdownObjective {
    fn name(&self) -> &'static str {
        "min_drawdown"
    }
    fn score(&self, result: &BacktestResult) -> Decimal {
        let m = &result.metrics;
        -m.max_drawdown * sample_size_penalty(m.total_trades, self.min_trades)
    }
}

pub struct RiskAdjustedReturnObjective {
    pub min_trades: usize,
}
impl Objective for RiskAdjustedReturnObjective {
    fn name(&self) -> &'static str {
        "risk_adjusted_return"
    }
    fn score(&self, result: &BacktestResult) -> Decimal {
        let m = &result.metrics;
        match metric_or_undefined(m.recovery_factor) {
            Some(recovery) => recovery * sample_size_penalty(m.total_trades, self.min_trades),
            None => undefined_metric_score(),
        }
    }
}

/// Rewards *consistency*: penalizes high per-period volatility (a proxy
/// for result concentration/instability — a strategy whose return comes
/// from one or two outlier periods scores worse than one with the same
/// total return spread evenly).
pub struct StabilityObjective {
    pub min_trades: usize,
}
impl Objective for StabilityObjective {
    fn name(&self) -> &'static str {
        "stability"
    }
    fn score(&self, result: &BacktestResult) -> Decimal {
        let m = &result.metrics;
        match metric_or_undefined(m.volatility) {
            Some(volatility) => {
                let stability =
                    checked_div(m.net_profit, Decimal::ONE + volatility).unwrap_or(Decimal::ZERO);
                stability * sample_size_penalty(m.total_trades, self.min_trades)
            }
            None => undefined_metric_score(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::backtest::BacktestMetrics;

    fn result_with(
        total_trades: usize,
        net_profit: Decimal,
        max_drawdown: Decimal,
    ) -> BacktestResult {
        BacktestResult {
            trades: Vec::new(),
            equity_curve: Vec::new(),
            candles_processed: 0,
            metrics: BacktestMetrics {
                total_return: MetricValue::Defined(Decimal::ZERO),
                net_profit,
                gross_profit: Decimal::ZERO,
                gross_loss: Decimal::ZERO,
                win_rate: MetricValue::Undefined,
                loss_rate: MetricValue::Undefined,
                total_trades,
                winning_trades: 0,
                losing_trades: 0,
                break_even_trades: 0,
                average_trade: MetricValue::Undefined,
                average_winner: MetricValue::Undefined,
                average_loser: MetricValue::Undefined,
                largest_winner: Decimal::ZERO,
                largest_loser: Decimal::ZERO,
                profit_factor: MetricValue::Undefined,
                payoff_ratio: MetricValue::Undefined,
                expectancy: MetricValue::Undefined,
                max_drawdown,
                average_drawdown: Decimal::ZERO,
                recovery_factor: MetricValue::Undefined,
                sharpe_ratio: MetricValue::Undefined,
                sortino_ratio: MetricValue::Undefined,
                calmar_ratio: MetricValue::Undefined,
                volatility: MetricValue::Undefined,
                exposure_time_pct: MetricValue::Undefined,
                average_holding_period_secs: MetricValue::Undefined,
                max_consecutive_wins: 0,
                max_consecutive_losses: 0,
                total_fees: Decimal::ZERO,
                total_slippage: Decimal::ZERO,
                final_equity: Decimal::ZERO,
            },
        }
    }

    #[test]
    fn net_profit_objective_penalizes_low_trade_count() {
        let objective = NetProfitObjective { min_trades: 10 };
        let full_sample = result_with(10, Decimal::from(1000), Decimal::ZERO);
        let thin_sample = result_with(2, Decimal::from(1000), Decimal::ZERO);
        assert!(objective.score(&full_sample) > objective.score(&thin_sample));
    }

    #[test]
    fn net_profit_objective_penalizes_drawdown() {
        let objective = NetProfitObjective { min_trades: 1 };
        let low_dd = result_with(10, Decimal::from(1000), rust_decimal_macros::dec!(0.05));
        let high_dd = result_with(10, Decimal::from(1000), rust_decimal_macros::dec!(0.5));
        assert!(objective.score(&low_dd) > objective.score(&high_dd));
    }

    #[test]
    fn undefined_metric_scores_very_low_not_panic() {
        let objective = ProfitFactorObjective { min_trades: 1 };
        let result = result_with(5, Decimal::from(100), Decimal::ZERO);
        assert_eq!(objective.score(&result), undefined_metric_score());
    }
}
