# Strategies

`domain::strategy::TradingStrategy` — one trait, evaluated against a
`StrategyContext` (a `MarketSnapshot` + recent events + `StrategyParams`
overrides) to produce a `StrategyResult` (action, optional entry/stop/
target, confidence, reasons, indicators used).

## Built-in strategies

| Strategy | Compatible regimes | Core signal |
|---|---|---|
| `momentum` | `TrendingUp`, `TrendingDown`, `Breakout` | Rate-of-change over a configurable period vs. a threshold, with EMA9/20 trend confirmation. |
| `breakout` | `Breakout`, `HighVolatility` | Price breaking the N-period high/low with volume confirmation. |
| `trend_following` | `TrendingUp`, `TrendingDown` | EMA20/50/200 alignment + ADX trend strength. |
| `mean_reversion` | `Ranging`, `LowVolatility` | RSI extremes + Bollinger Band position. |

Each is wired (`app::modules::build_strategy_registry`) with an
`AtrStop` (period 14, 2x multiplier) and a `RiskRewardTarget` (2:1) —
the stop/target *calculators* are fixed per deployment; per-request or
per-optimization-candidate behavior still flows through
`StrategyParams`/`context.params.get_or(key, default)`, which every
built-in strategy honors for its own tunable thresholds (this is what
makes `RunOptimization`'s search space meaningful).

## Ensemble

`EnsembleStrategy` is not a registry entry — `EvaluateMarketSignalUseCase`
synthesizes one on the fly whenever a caller's `requested_strategies`
names more than one strategy, with equal weighting
(`1 / requested.len()`) and `domain::services::signal_combiner::combine`
resolving the weighted vote. A member strategy that errors (e.g.
insufficient candle history for its own, stricter minimum) simply
abstains rather than failing the whole ensemble evaluation.

`config::strategy::enabled_strategies` lists `"ensemble"` alongside the
four real strategy names purely to advertise that ensemble evaluation is
available — `app::modules::build_strategy_registry` recognizes and
silently skips it (and any other unrecognized name) rather than trying
to register it.

## `StrategyRegistry`

Built once, explicitly, in the composition root
(`app::modules::build_strategy_registry`) and injected into use cases —
deliberately not a global/`static`/service-locator. `ValidateStrategy`
and `EvaluateSignal` both resolve strategies through the same registry
instance.
