# Feature Contracts

Canonical schema: `FeatureSchemaSet::v1()` in
`src/domain/feature/feature_schema.rs` — 34 entries, one per
`FeatureName::ALL` variant, matching exactly what
`domain::services::feature_calculator::calculate_feature_set` computes.
`GetFeatureSchema` serves this schema over gRPC; the two are kept in
sync by hand (there's no macro/derive tying them together — if you add a
`FeatureName` variant, update both).

| Feature | Type | Nullable | Source |
|---|---|---|---|
| `rsi_14` | numeric | yes | indicator |
| `atr_14` | numeric | yes | indicator |
| `ema_9` / `ema_20` / `ema_50` / `ema_200` | numeric | yes | indicator |
| `ema_20_50_distance` | numeric | yes | indicator |
| `price_ema_distance` | numeric | yes | indicator |
| `ma_slope` | numeric | yes | indicator |
| `macd_line` / `macd_signal` / `macd_histogram` | numeric | yes | indicator |
| `bollinger_width` / `bollinger_position` | numeric | yes | indicator |
| `vwap_distance` | numeric | yes | indicator |
| `volume_ratio` / `average_volume` | numeric | yes | indicator |
| `realized_volatility` | numeric | yes | indicator |
| `rolling_return` / `momentum` / `rate_of_change` | numeric | yes | indicator |
| `spread_bps` / `order_book_imbalance` | numeric | yes | market_microstructure |
| `funding_rate` / `open_interest_change` | numeric | yes | derivatives |
| `market_regime` | categorical | yes | regime |
| `regime_confidence` | numeric | yes | regime |
| `news_severity` / `news_sentiment` | categorical | yes | news |
| `hour_of_day` / `day_of_week` | numeric | **no** | calendar |
| `timeframe` | categorical | **no** | calendar |
| `candidate_strategy` | categorical | yes | strategy |
| `strategy_raw_confidence` | numeric | yes | strategy |

"Nullable" means the feature can be `Feature::missing(name)` (no
`FeatureValue`) rather than an error — e.g. every indicator-backed
feature is missing when the input candle series is shorter than that
indicator's warm-up period. `hour_of_day`/`day_of_week`/`timeframe` are
trivial passthroughs of the observation timestamp/timeframe and are
never missing.

## Wire representation

`FeatureEntry` (proto) has a `oneof value { numeric_value string,
categorical_value string, bool_value bool }`, unset for a missing
feature. No `bool`-typed feature exists in the `v1` schema today, but
the wire format and `domain::feature::FeatureValue` both support it.

## Determinism

`FeatureSet::deterministic_hash()` is a pure function of the computed
feature values — `calculate_feature_set` is itself a pure function of
its `FeatureContext` (candles + optional order book/funding/open
interest/news + optional strategy evaluation), so identical inputs
always hash identically. This is what backs `CalculateFeatures`'
`deterministic_hash` response field and is proven by a dedicated
property test (`tests/property::feature_set_hash_is_deterministic_for_identical_candles`).
