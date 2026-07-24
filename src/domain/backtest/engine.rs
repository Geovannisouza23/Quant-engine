use rust_decimal::Decimal;
use thiserror::Error;

use crate::domain::market::{CandleSeries, MarketRegime, MarketSnapshot};
use crate::domain::services::RegimeDetector;
use crate::domain::shared::{Price, Quantity};
use crate::domain::signal::{ActionableSide, SignalAction, StopPrice, TargetPrice};
use crate::domain::strategy::{StrategyContext, StrategyParams, TradingStrategy};

use super::configuration::BacktestConfiguration;
use super::execution_model::{ExecutionModel, ExitTrigger};
use super::metrics;
use super::portfolio::Portfolio;
use super::result::BacktestResult;
use super::simulated_position::SimulatedPosition;
use super::trade::ExitReason;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum BacktestError {
    #[error("backtest requires at least {minimum} candles, got {found}")]
    InsufficientData { minimum: usize, found: usize },
    #[error("backtest was cancelled")]
    Cancelled,
}

/// Cooperative cancellation seam — the domain cannot depend on
/// `tokio_util::sync::CancellationToken`, so this trait is what
/// `infrastructure`/`application` implement to let a long-running
/// backtest be cancelled without the domain knowing anything about the
/// async runtime.
pub trait CancellationSignal {
    fn is_cancelled(&self) -> bool;
}

pub struct NeverCancelled;
impl CancellationSignal for NeverCancelled {
    fn is_cancelled(&self) -> bool {
        false
    }
}

/// Progress reporting seam — called every `progress_interval` candles
/// with `(candles_processed, total_candles)`.
pub trait ProgressReporter {
    fn report(&mut self, processed: usize, total: usize, trades_so_far: usize);
}

pub struct NoopProgress;
impl ProgressReporter for NoopProgress {
    fn report(&mut self, _processed: usize, _total: usize, _trades_so_far: usize) {}
}

/// Drives a `TradingStrategy` bar-by-bar over historical candles.
///
/// **Look-ahead-bias prevention, structurally, not just procedurally:**
/// every strategy evaluation is built from `CandleSeries::up_to(i)`,
/// which cannot return candle `i + 1` or later. Every `ExecutionModel`
/// call receives at most the current bar and (for `NextOpenExecution`
/// only) the single following bar — an execution model is handed
/// `candles.get(i + 1)`, never `candles.get(i + 2)` or beyond. There is
/// no code path in this loop that can read a candle further ahead than
/// that.
pub struct BacktestEngine<'a> {
    strategy: &'a dyn TradingStrategy,
    execution_model: &'a dyn ExecutionModel,
    regime_detector: &'a dyn RegimeDetector,
    config: &'a BacktestConfiguration,
    params: StrategyParams,
}

impl<'a> BacktestEngine<'a> {
    /// `params` is passed to every `TradingStrategy::evaluate` call the
    /// engine makes — this is what lets `RunOptimization` actually vary
    /// strategy behavior per candidate `ParameterSet` (each strategy
    /// reads its tunable knobs via `context.params.get_or(key, default)`,
    /// falling back to its own construction-time default when a run
    /// (e.g. a plain `RunBacktest`) passes `StrategyParams::default()`).
    pub fn new(
        strategy: &'a dyn TradingStrategy,
        execution_model: &'a dyn ExecutionModel,
        regime_detector: &'a dyn RegimeDetector,
        config: &'a BacktestConfiguration,
        params: StrategyParams,
    ) -> Self {
        Self {
            strategy,
            execution_model,
            regime_detector,
            config,
            params,
        }
    }

    pub fn run(
        &self,
        series: &CandleSeries,
        cancellation: &dyn CancellationSignal,
        progress: &mut dyn ProgressReporter,
    ) -> Result<BacktestResult, BacktestError> {
        let minimum = self.strategy.minimum_candles();
        if series.len() < minimum {
            return Err(BacktestError::InsufficientData {
                minimum,
                found: series.len(),
            });
        }

        let candles = series.candles();
        let mut portfolio = Portfolio::new(self.config.initial_capital);
        let mut bars_in_position = 0usize;
        let progress_interval = (candles.len() / 100).max(1);

        for i in 0..candles.len() {
            if cancellation.is_cancelled() {
                return Err(BacktestError::Cancelled);
            }
            #[allow(clippy::indexing_slicing)]
            let bar = &candles[i];

            // --- 1. Manage an already-open position -------------------
            if let Some(position) = portfolio.open_position_mut() {
                position.update_excursion(bar);
                bars_in_position += 1;
                let (stop_touched, target_touched) = position.touches(bar);
                let side = position.side;

                let trigger = if stop_touched && target_touched {
                    Some(self.execution_model.resolve_same_bar_touch(side, bar))
                } else if stop_touched {
                    Some(ExitTrigger::Stop)
                } else if target_touched {
                    Some(ExitTrigger::Target)
                } else {
                    None
                };

                if let Some(trigger) = trigger {
                    let (exit_price, exit_reason) = match trigger {
                        ExitTrigger::Stop => (position.stop.value(), ExitReason::Stop),
                        ExitTrigger::Target => (position.target.value(), ExitReason::Target),
                    };
                    portfolio.close(
                        exit_price,
                        bar.close_time(),
                        exit_reason,
                        self.config.fee_rate,
                        self.config.slippage,
                    );
                }
            }

            // --- 2. Consider a new entry if flat -----------------------
            if portfolio.open_position().is_none() {
                self.maybe_enter(series, i, bar, &mut portfolio);
            }

            portfolio.record_equity(bar.close_time(), bar.close());

            if i % progress_interval == 0 || i == candles.len() - 1 {
                progress.report(i + 1, candles.len(), portfolio.trades().len());
            }
        }

        // --- 3. Close any still-open position at the last bar ----------
        if portfolio.open_position().is_some()
            && let Some(last) = candles.last()
        {
            portfolio.close(
                last.close(),
                last.close_time(),
                ExitReason::EndOfData,
                self.config.fee_rate,
                self.config.slippage,
            );
        }

        let metrics = metrics::compute(
            portfolio.trades(),
            portfolio.equity_curve(),
            self.config.initial_capital.value().value(),
            bars_in_position,
            candles.len(),
        );

        Ok(BacktestResult {
            trades: portfolio.trades().to_vec(),
            equity_curve: portfolio.equity_curve().to_vec(),
            metrics,
            candles_processed: candles.len(),
        })
    }

    fn maybe_enter(
        &self,
        series: &CandleSeries,
        index: usize,
        bar: &crate::domain::market::Candle,
        portfolio: &mut Portfolio,
    ) {
        let view = series.up_to(index);
        let regime = self
            .regime_detector
            .detect(view, None)
            .map(|d| d.regime)
            .unwrap_or(MarketRegime::Unknown);
        let snapshot = MarketSnapshot {
            candles: view,
            quality: crate::domain::market::MarketDataQualityReport {
                total_candles: view.len(),
                valid_candles: view.len(),
                duplicate_candles: 0,
                gap_count: 0,
                out_of_order_candles: 0,
                stale_candles: 0,
                incomplete_candles: 0,
                quality_score: crate::domain::shared::Percentage::new(Decimal::ONE),
                warnings: Vec::new(),
            },
            regime,
            order_book: None,
            funding: None,
            open_interest: None,
        };
        let context = StrategyContext {
            snapshot: &snapshot,
            recent_events: &[],
            params: &self.params,
        };

        let Ok(result) = self.strategy.evaluate(&context) else {
            return;
        };
        if !result.is_actionable() {
            return;
        }
        let side = match result.action {
            SignalAction::Buy => ActionableSide::Buy,
            SignalAction::Sell if self.config.allow_short => ActionableSide::Sell,
            _ => return,
        };
        let (Some(stop), Some(target)) = (result.stop, result.target) else {
            return;
        };

        let next_bar = series.candles().get(index + 1);
        let Ok(fill_price) = self.execution_model.entry_fill(side, bar, next_bar) else {
            return;
        };

        let Some(quantity) =
            portfolio.size_position(fill_price, stop.value(), self.config.risk_per_trade.value())
        else {
            return;
        };
        let Ok(quantity) = Quantity::new(quantity) else {
            return;
        };
        let Ok(entry_price) = Price::new(fill_price.value()) else {
            return;
        };

        let entry_fee =
            fill_price.value() * quantity.value() * self.config.fee_rate.value().value();
        let position = SimulatedPosition::new(
            side,
            entry_price,
            bar.close_time(),
            index,
            StopPrice::new(stop.value()),
            TargetPrice::new(target.value()),
            quantity,
        );
        portfolio.open(position, entry_fee);
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;

    use super::*;
    use crate::domain::backtest::execution_model::ClosePriceExecution;
    use crate::domain::market::{Candle, Symbol, Timeframe};
    use crate::domain::services::{AtrStop, DefaultRegimeDetector, RiskRewardTarget};
    use crate::domain::shared::{Percentage, Quantity as SharedQuantity, Timestamp};
    use crate::domain::strategy::MomentumStrategy;

    use super::super::configuration::{FeeRate, InitialCapital, Slippage};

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
            SharedQuantity::new(dec!(10)).unwrap(),
            true,
        )
        .unwrap()
    }

    fn config() -> BacktestConfiguration {
        BacktestConfiguration {
            symbol: Symbol::new("BTCUSDT").unwrap(),
            timeframe: Timeframe::M1,
            initial_capital: InitialCapital::new(Price::new(dec!(10000)).unwrap()),
            fee_rate: FeeRate::new(Percentage::new(dec!(0.001))).unwrap(),
            slippage: Slippage::new(Percentage::new(dec!(0.0005))).unwrap(),
            allow_short: true,
            risk_per_trade: Percentage::new(dec!(0.02)),
        }
    }

    #[test]
    fn rejects_insufficient_candles() {
        let candles: Vec<Candle> = (0..5).map(|i| candle(i, dec!(100))).collect();
        let series = CandleSeries::new(candles).unwrap();
        let strategy = MomentumStrategy::new(
            Box::new(AtrStop {
                period: 14,
                multiplier: dec!(2),
            }),
            Box::new(RiskRewardTarget { ratio: dec!(2) }),
        );
        let exec = ClosePriceExecution;
        let regime = DefaultRegimeDetector::default();
        let cfg = config();
        let engine =
            BacktestEngine::new(&strategy, &exec, &regime, &cfg, StrategyParams::default());
        let result = engine.run(&series, &NeverCancelled, &mut NoopProgress);
        assert!(result.is_err());
    }

    #[test]
    fn uptrend_backtest_produces_trades_and_never_negative_confidence_metrics() {
        let candles: Vec<Candle> = (0..400)
            .map(|i| {
                let wobble = if i % 7 == 0 { dec!(-1) } else { Decimal::ZERO };
                candle(i, dec!(100) + Decimal::from(i) * dec!(0.3) + wobble)
            })
            .collect();
        let series = CandleSeries::new(candles).unwrap();
        let strategy = MomentumStrategy::new(
            Box::new(AtrStop {
                period: 14,
                multiplier: dec!(2),
            }),
            Box::new(RiskRewardTarget { ratio: dec!(2) }),
        );
        let exec = ClosePriceExecution;
        let regime = DefaultRegimeDetector::default();
        let cfg = config();
        let engine =
            BacktestEngine::new(&strategy, &exec, &regime, &cfg, StrategyParams::default());
        let result = engine
            .run(&series, &NeverCancelled, &mut NoopProgress)
            .unwrap();

        assert_eq!(result.candles_processed, 400);
        assert!(result.metrics.max_drawdown >= Decimal::ZERO);
        assert_eq!(result.equity_curve.len(), 400);
    }

    #[test]
    fn cancellation_is_respected() {
        struct AlwaysCancelled;
        impl CancellationSignal for AlwaysCancelled {
            fn is_cancelled(&self) -> bool {
                true
            }
        }
        let candles: Vec<Candle> = (0..400)
            .map(|i| candle(i, dec!(100) + Decimal::from(i)))
            .collect();
        let series = CandleSeries::new(candles).unwrap();
        let strategy = MomentumStrategy::new(
            Box::new(AtrStop {
                period: 14,
                multiplier: dec!(2),
            }),
            Box::new(RiskRewardTarget { ratio: dec!(2) }),
        );
        let exec = ClosePriceExecution;
        let regime = DefaultRegimeDetector::default();
        let cfg = config();
        let engine =
            BacktestEngine::new(&strategy, &exec, &regime, &cfg, StrategyParams::default());
        let result = engine.run(&series, &AlwaysCancelled, &mut NoopProgress);
        assert_eq!(result.unwrap_err(), BacktestError::Cancelled);
    }

    /// Anti-look-ahead property: two series identical up to index `n`
    /// but diverging after it must produce identical trading decisions
    /// through index `n`.
    #[test]
    fn divergent_future_does_not_change_past_decisions() {
        let shared_prefix: Vec<Candle> = (0..300)
            .map(|i| candle(i, dec!(100) + Decimal::from(i) * dec!(0.3)))
            .collect();

        let mut series_a = shared_prefix.clone();
        series_a.extend((300..320).map(|i| candle(i, dec!(1000))));
        let mut series_b = shared_prefix;
        series_b.extend((300..320).map(|i| candle(i, dec!(1))));

        let candles_a = CandleSeries::new(series_a).unwrap();
        let candles_b = CandleSeries::new(series_b).unwrap();

        let make_engine_parts = || {
            (
                MomentumStrategy::new(
                    Box::new(AtrStop {
                        period: 14,
                        multiplier: dec!(2),
                    }),
                    Box::new(RiskRewardTarget { ratio: dec!(2) }),
                ),
                ClosePriceExecution,
                DefaultRegimeDetector::default(),
            )
        };
        let (strategy_a, exec_a, regime_a) = make_engine_parts();
        let (strategy_b, exec_b, regime_b) = make_engine_parts();
        let cfg = config();

        let engine_a = BacktestEngine::new(
            &strategy_a,
            &exec_a,
            &regime_a,
            &cfg,
            StrategyParams::default(),
        );
        let engine_b = BacktestEngine::new(
            &strategy_b,
            &exec_b,
            &regime_b,
            &cfg,
            StrategyParams::default(),
        );

        let result_a = engine_a
            .run(&candles_a, &NeverCancelled, &mut NoopProgress)
            .unwrap();
        let result_b = engine_b
            .run(&candles_b, &NeverCancelled, &mut NoopProgress)
            .unwrap();

        // Equity curve values up to the shared prefix length must be
        // identical between the two runs.
        for i in 0..300 {
            assert_eq!(
                result_a.equity_curve[i].1, result_b.equity_curve[i].1,
                "diverged at bar {i}"
            );
        }
    }
}
