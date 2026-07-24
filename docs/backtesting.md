# Backtesting

`domain::backtest::BacktestEngine::run(series, cancellation, progress)`
— the core loop, and the single point of anti-look-ahead enforcement:
at step `i`, the engine only ever hands a strategy
`series.up_to(i)` (inclusive of `i`, structurally incapable of returning
`i+1` or later). This is proven, not just asserted, by
`tests/property::candle_series_up_to_is_blind_to_whatever_comes_after_it`
(two series sharing a prefix but diverging after it must agree on every
`up_to` result within the shared prefix).

## Execution models (`domain::backtest::execution_model`)

| Model | Fill price |
|---|---|
| `ClosePriceExecution` | The signal candle's own close — optimistic, no lookahead risk but unrealistic. |
| `NextOpenExecution` | The *next* candle's open — structurally cannot see past that candle, since the engine only advances one candle at a time. |
| `OhlcExecution` | Simulates intra-candle path using the full OHLC. |
| `ConservativeExecution` (default) | The most pessimistic plausible fill among the above, biasing metrics against overfitting. |

Selected via `BacktestConfig.execution_model` on the wire
(`CLOSE_PRICE`/`NEXT_OPEN`/`OHLC`/`CONSERVATIVE`).

## Metrics (`domain::backtest::metrics`)

Every ratio is computed via `checked_div`, never bare `/` — a metric
that would otherwise divide by zero (e.g. `profit_factor` with zero
losses) resolves to `MetricValue::Undefined`, a typed "this metric
doesn't apply here," not a panic or a fabricated number. `max_drawdown`/
`average_drawdown` are both non-negative magnitudes (proven by
`tests/property::stddev_is_never_negative`'s sibling checks on the
underlying statistics, and by the metrics module's own inline tests).

## Optimization (`domain::optimizer`)

`RunOptimization` runs `GridSearch` or `RandomSearch` (a hand-rolled
`SplitMix64` PRNG, not the `rand` crate — kept deterministic and
dependency-free for domain purity) over a `SearchSpace`, scoring each
candidate with one of: `NetProfitObjective` (default),
`ProfitFactorObjective`, `SharpeObjective`, `SortinoObjective`,
`MinDrawdownObjective`, `RiskAdjustedReturnObjective`,
`StabilityObjective` — every objective penalizes low trade counts
(`min_trades_for_full_confidence`, default 5) rather than ranking
candidates by raw profit alone, so a strategy that got lucky on 2 trades
doesn't outrank one that was consistently profitable over 50.

Walk-forward (`domain::simulation::walk_forward`) and Monte Carlo
(`domain::simulation::monte_carlo`) are implemented and unit-tested as
domain algorithms but not yet wired end-to-end into
`RunOptimizationUseCase`'s `walk_forward`/`monte_carlo` request flags —
a request setting either flag today runs the same single-pass search as
one that doesn't.

## Resource scheduling

`RunBacktest`/`RunOptimization` acquire a permit from the shared
`ResourceScheduler` (`infrastructure::execution::SemaphoreResourceScheduler`,
one semaphore for `Backtest`/`FeatureBatch`/`Optimization` combined when
`resources.heavy_job_mutual_exclusion` is `true`, the default — sized
for the 4-vCPU deployment target) before starting; realtime RPCs never
go through it.
