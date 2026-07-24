use rust_decimal::{Decimal, MathematicalOps};
use serde::{Deserialize, Serialize};

use crate::domain::shared::{Timestamp, checked_div};

use super::trade::{ExitReason, Trade};

/// A metric that may be legitimately undefined for a degenerate sample
/// (zero trades, zero losing trades so profit factor has no denominator,
/// zero variance so Sharpe has no denominator, ...) — never silently
/// zero, never a panic from dividing by zero. `Serialize`/`Deserialize`
/// derived for the Postgres-JSONB-persistence reason documented on
/// `domain::shared::Price`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MetricValue {
    Defined(Decimal),
    Undefined,
}

impl MetricValue {
    fn from_div(numerator: Decimal, denominator: Decimal) -> Self {
        checked_div(numerator, denominator)
            .map(MetricValue::Defined)
            .unwrap_or(MetricValue::Undefined)
    }

    pub fn value(&self) -> Option<Decimal> {
        match self {
            MetricValue::Defined(v) => Some(*v),
            MetricValue::Undefined => None,
        }
    }
}

/// Performance metrics for a completed backtest. Sharpe/Sortino/Calmar
/// are computed **per-period** (one value per equity-curve step), not
/// annualized — the metric alone doesn't know the candle timeframe's
/// wall-clock duration; annualizing (multiplying by `sqrt(periods_per_year)`)
/// is an application-layer concern once the timeframe is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BacktestMetrics {
    pub total_return: MetricValue,
    pub net_profit: Decimal,
    pub gross_profit: Decimal,
    pub gross_loss: Decimal,
    pub win_rate: MetricValue,
    pub loss_rate: MetricValue,
    pub total_trades: usize,
    pub winning_trades: usize,
    pub losing_trades: usize,
    pub break_even_trades: usize,
    pub average_trade: MetricValue,
    pub average_winner: MetricValue,
    pub average_loser: MetricValue,
    pub largest_winner: Decimal,
    pub largest_loser: Decimal,
    pub profit_factor: MetricValue,
    pub payoff_ratio: MetricValue,
    pub expectancy: MetricValue,
    pub max_drawdown: Decimal,
    pub average_drawdown: Decimal,
    pub recovery_factor: MetricValue,
    pub sharpe_ratio: MetricValue,
    pub sortino_ratio: MetricValue,
    pub calmar_ratio: MetricValue,
    pub volatility: MetricValue,
    pub exposure_time_pct: MetricValue,
    pub average_holding_period_secs: MetricValue,
    pub max_consecutive_wins: usize,
    pub max_consecutive_losses: usize,
    pub total_fees: Decimal,
    pub total_slippage: Decimal,
    pub final_equity: Decimal,
}

pub fn compute(
    trades: &[Trade],
    equity_curve: &[(Timestamp, Decimal)],
    initial_capital: Decimal,
    bars_in_position: usize,
    total_bars: usize,
) -> BacktestMetrics {
    let total_trades = trades.len();
    let winners: Vec<&Trade> = trades.iter().filter(|t| t.is_winner()).collect();
    let losers: Vec<&Trade> = trades.iter().filter(|t| t.is_loser()).collect();
    let break_even_trades = total_trades - winners.len() - losers.len();

    let gross_profit: Decimal = winners.iter().map(|t| t.pnl).sum();
    let gross_loss: Decimal = losers.iter().map(|t| -t.pnl).sum(); // positive magnitude
    let net_profit: Decimal = trades.iter().map(|t| t.pnl).sum();
    let total_fees: Decimal = trades.iter().map(|t| t.fees).sum();
    let total_slippage: Decimal = trades.iter().map(|t| t.slippage).sum();

    let final_equity = equity_curve
        .last()
        .map(|(_, e)| *e)
        .unwrap_or(initial_capital);
    let total_return = MetricValue::from_div(final_equity - initial_capital, initial_capital);

    let total_trades_dec = Decimal::from(total_trades);
    let win_rate = MetricValue::from_div(Decimal::from(winners.len()), total_trades_dec);
    let loss_rate = MetricValue::from_div(Decimal::from(losers.len()), total_trades_dec);
    let average_trade = MetricValue::from_div(net_profit, total_trades_dec);
    let average_winner = MetricValue::from_div(gross_profit, Decimal::from(winners.len()));
    let average_loser = MetricValue::from_div(gross_loss, Decimal::from(losers.len()));

    let largest_winner = winners
        .iter()
        .map(|t| t.pnl)
        .fold(Decimal::ZERO, Decimal::max);
    let largest_loser = losers
        .iter()
        .map(|t| t.pnl)
        .fold(Decimal::ZERO, Decimal::min);

    let profit_factor = MetricValue::from_div(gross_profit, gross_loss);
    let payoff_ratio = match (average_winner, average_loser) {
        (MetricValue::Defined(w), MetricValue::Defined(l)) if !l.is_zero() => {
            MetricValue::Defined(w / l.abs())
        }
        _ => MetricValue::Undefined,
    };
    let expectancy = average_trade;

    let (max_drawdown, average_drawdown) = drawdowns(equity_curve);
    let recovery_factor = MetricValue::from_div(net_profit, max_drawdown);

    let returns = period_returns(equity_curve);
    let (mean_return, volatility) = mean_and_std_dev(&returns);
    let sharpe_ratio = match volatility {
        MetricValue::Defined(v) if !v.is_zero() => {
            MetricValue::Defined(checked_div(mean_return, v).unwrap_or(Decimal::ZERO))
        }
        _ => MetricValue::Undefined,
    };
    let downside_returns: Vec<Decimal> = returns
        .iter()
        .copied()
        .filter(|&r| r < Decimal::ZERO)
        .collect();
    let (_, downside_deviation) = mean_and_std_dev(&downside_returns);
    let sortino_ratio = match downside_deviation {
        MetricValue::Defined(v) if !v.is_zero() => {
            MetricValue::Defined(checked_div(mean_return, v).unwrap_or(Decimal::ZERO))
        }
        _ => MetricValue::Undefined,
    };
    let calmar_ratio = match total_return {
        MetricValue::Defined(r) if !max_drawdown.is_zero() => {
            MetricValue::Defined(checked_div(r, max_drawdown).unwrap_or(Decimal::ZERO))
        }
        _ => MetricValue::Undefined,
    };

    let exposure_time_pct = MetricValue::from_div(
        Decimal::from(bars_in_position),
        Decimal::from(total_bars.max(1)),
    );

    let holding_seconds: Vec<Decimal> = trades
        .iter()
        .map(|t| Decimal::from(t.holding_period().num_seconds().max(0)))
        .collect();
    let average_holding_period_secs = MetricValue::from_div(
        holding_seconds.iter().sum(),
        Decimal::from(holding_seconds.len().max(1)).min(total_trades_dec.max(Decimal::ONE)),
    );

    let (max_consecutive_wins, max_consecutive_losses) = consecutive_streaks(trades);

    BacktestMetrics {
        total_return,
        net_profit,
        gross_profit,
        gross_loss,
        win_rate,
        loss_rate,
        total_trades,
        winning_trades: winners.len(),
        losing_trades: losers.len(),
        break_even_trades,
        average_trade,
        average_winner,
        average_loser,
        largest_winner,
        largest_loser,
        profit_factor,
        payoff_ratio,
        expectancy,
        max_drawdown,
        average_drawdown,
        recovery_factor,
        sharpe_ratio,
        sortino_ratio,
        calmar_ratio,
        volatility,
        exposure_time_pct,
        average_holding_period_secs,
        max_consecutive_wins,
        max_consecutive_losses,
        total_fees,
        total_slippage,
        final_equity,
    }
}

/// `(max_drawdown, average_drawdown)`, both positive magnitudes, computed
/// as peak-to-trough decline over the equity curve.
fn drawdowns(equity_curve: &[(Timestamp, Decimal)]) -> (Decimal, Decimal) {
    if equity_curve.is_empty() {
        return (Decimal::ZERO, Decimal::ZERO);
    }
    let mut peak = equity_curve[0].1;
    let mut max_dd = Decimal::ZERO;
    let mut drawdown_sum = Decimal::ZERO;
    let mut drawdown_samples = 0usize;
    for &(_, equity) in equity_curve {
        peak = peak.max(equity);
        if peak.is_zero() {
            continue;
        }
        let dd = checked_div(peak - equity, peak).unwrap_or(Decimal::ZERO);
        if dd > Decimal::ZERO {
            drawdown_sum += dd;
            drawdown_samples += 1;
        }
        max_dd = max_dd.max(dd);
    }
    let avg_dd =
        checked_div(drawdown_sum, Decimal::from(drawdown_samples.max(1))).unwrap_or(Decimal::ZERO);
    (max_dd, avg_dd)
}

fn period_returns(equity_curve: &[(Timestamp, Decimal)]) -> Vec<Decimal> {
    equity_curve
        .windows(2)
        .filter_map(|w| {
            let (prev, next) = (w[0].1, w[1].1);
            checked_div(next - prev, prev)
        })
        .collect()
}

fn mean_and_std_dev(values: &[Decimal]) -> (Decimal, MetricValue) {
    if values.is_empty() {
        return (Decimal::ZERO, MetricValue::Undefined);
    }
    let n = Decimal::from(values.len());
    let mean = checked_div(values.iter().sum(), n).unwrap_or(Decimal::ZERO);
    let variance = checked_div(values.iter().map(|v| (*v - mean) * (*v - mean)).sum(), n)
        .unwrap_or(Decimal::ZERO);
    (
        mean,
        MetricValue::Defined(variance.sqrt().unwrap_or(Decimal::ZERO)),
    )
}

fn consecutive_streaks(trades: &[Trade]) -> (usize, usize) {
    let mut max_wins = 0usize;
    let mut max_losses = 0usize;
    let mut current_wins = 0usize;
    let mut current_losses = 0usize;
    for trade in trades {
        match trade.exit_reason {
            ExitReason::Target if trade.is_winner() => {
                current_wins += 1;
                current_losses = 0;
            }
            _ if trade.is_winner() => {
                current_wins += 1;
                current_losses = 0;
            }
            _ if trade.is_loser() => {
                current_losses += 1;
                current_wins = 0;
            }
            _ => {
                current_wins = 0;
                current_losses = 0;
            }
        }
        max_wins = max_wins.max(current_wins);
        max_losses = max_losses.max(current_losses);
    }
    (max_wins, max_losses)
}

#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;

    use super::*;
    use crate::domain::shared::{Price, Quantity};
    use crate::domain::signal::ActionableSide;

    fn trade(pnl: Decimal, exit_reason: ExitReason) -> Trade {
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
            exit_reason,
            mfe: Decimal::ZERO,
            mae: Decimal::ZERO,
        }
    }

    #[test]
    fn no_trades_yields_undefined_win_rate() {
        let metrics = compute(&[], &[], dec!(1000), 0, 1);
        assert_eq!(metrics.win_rate, MetricValue::Undefined);
        assert_eq!(metrics.total_trades, 0);
    }

    #[test]
    fn profit_factor_undefined_with_zero_losses() {
        let trades = vec![
            trade(dec!(10), ExitReason::Target),
            trade(dec!(5), ExitReason::Target),
        ];
        let metrics = compute(&trades, &[], dec!(1000), 2, 2);
        assert_eq!(metrics.profit_factor, MetricValue::Undefined);
        assert_eq!(metrics.gross_loss, Decimal::ZERO);
    }

    #[test]
    fn drawdown_is_never_positive_direction_of_decline() {
        let curve = vec![
            (Timestamp::now(), dec!(1000)),
            (Timestamp::now(), dec!(1200)),
            (Timestamp::now(), dec!(900)),
            (Timestamp::now(), dec!(1100)),
        ];
        let (max_dd, avg_dd) = drawdowns(&curve);
        assert!(max_dd >= Decimal::ZERO);
        assert!(avg_dd >= Decimal::ZERO);
        assert!(max_dd >= avg_dd);
    }

    #[test]
    fn max_consecutive_streaks_are_tracked() {
        let trades = vec![
            trade(dec!(1), ExitReason::Target),
            trade(dec!(1), ExitReason::Target),
            trade(dec!(-1), ExitReason::Stop),
        ];
        let (wins, losses) = consecutive_streaks(&trades);
        assert_eq!(wins, 2);
        assert_eq!(losses, 1);
    }
}
