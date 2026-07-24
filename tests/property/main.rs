//! Property-based tests (via `proptest`) for invariants that matter
//! more than any single example: numeric bounds on indicators, the
//! anti-look-ahead structural guarantee `CandleSeries` is supposed to
//! provide, and deterministic-hash reproducibility for feature sets.
//! Complements (does not replace) the example-based `#[cfg(test)]` unit
//! tests already living next to each of these types.

use proptest::prelude::*;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;

use quant_engine::domain::feature::FeatureContext;
use quant_engine::domain::indicator::{Atr, Indicator, Rsi, StdDev};
use quant_engine::domain::market::{Candle, Symbol, Timeframe};
use quant_engine::domain::services::{
    DefaultRegimeDetector, RegimeThresholds, calculate_feature_set,
};
use quant_engine::domain::shared::{Id, Price, Quantity, Timestamp, checked_div};

/// Builds a candle series from a starting price and a sequence of small
/// signed deltas — every candle is internally OHLC-valid by construction
/// (`open`/`close` walk the price series, `high`/`low` pad by a fixed
/// spread, both clamped well above zero so `Price::new` never rejects
/// one).
fn build_candles(start_price_cents: i64, deltas: &[i32]) -> Vec<Candle> {
    let symbol = Symbol::new("BTCUSDT").expect("fixed literal is a valid symbol");
    let mut price = Decimal::new(start_price_cents.max(10_000), 2); // floor at $100.00
    let mut candles = Vec::with_capacity(deltas.len());
    for (i, delta) in deltas.iter().enumerate() {
        let open = price;
        let mut next = price + Decimal::new(*delta as i64, 2);
        if next <= Decimal::ZERO {
            next = Decimal::new(1, 2); // never let a random walk cross zero
        }
        let close = next;
        let high = open.max(close) + dec!(1.00);
        let low = (open.min(close) - dec!(1.00)).max(Decimal::new(1, 2));
        let open_time = Timestamp::new(
            chrono::DateTime::from_timestamp(i as i64 * 60, 0).expect("in-range timestamp"),
        );
        let close_time = Timestamp::new(
            chrono::DateTime::from_timestamp((i as i64 + 1) * 60, 0).expect("in-range timestamp"),
        );
        candles.push(
            Candle::new(
                symbol.clone(),
                Timeframe::M1,
                open_time,
                close_time,
                Price::new(open).expect("built above zero"),
                Price::new(high).expect("built above zero"),
                Price::new(low).expect("built above zero"),
                Price::new(close).expect("built above zero"),
                Quantity::new(dec!(10)).expect("fixed literal is a valid quantity"),
                true,
            )
            .expect("OHLC invariants hold by construction"),
        );
        price = next;
    }
    candles
}

fn deltas_strategy(len: std::ops::Range<usize>) -> impl Strategy<Value = Vec<i32>> {
    proptest::collection::vec(-500i32..500, len)
}

proptest! {
    #[test]
    fn rsi_is_always_within_zero_to_one_hundred(deltas in deltas_strategy(20..120)) {
        let candles = build_candles(1_000_000, &deltas);
        let rsi = Rsi::new(14).unwrap();
        let values = rsi.compute(&candles).unwrap();
        for value in values {
            prop_assert!(value >= Decimal::ZERO && value <= Decimal::from(100));
        }
    }

    #[test]
    fn atr_is_never_negative(deltas in deltas_strategy(20..120)) {
        let candles = build_candles(1_000_000, &deltas);
        let atr = Atr::new(14).unwrap();
        let values = atr.compute(&candles).unwrap();
        for value in values {
            prop_assert!(value >= Decimal::ZERO);
        }
    }

    #[test]
    fn stddev_is_never_negative(deltas in deltas_strategy(20..120)) {
        let candles = build_candles(1_000_000, &deltas);
        let stddev = StdDev::new(20).unwrap();
        let values = stddev.compute(&candles).unwrap();
        for value in values {
            prop_assert!(value >= Decimal::ZERO);
        }
    }

    /// `checked_div` is the domain's replacement for bare `/` precisely
    /// so a zero divisor degrades to `None` instead of a panic — the one
    /// property that justifies the whole convention.
    #[test]
    fn checked_div_never_panics_and_is_none_only_for_a_zero_divisor(
        numerator_cents in -100_000_000i64..100_000_000i64,
        divisor_cents in -100_000_000i64..100_000_000i64,
    ) {
        let numerator = Decimal::new(numerator_cents, 2);
        let divisor = Decimal::new(divisor_cents, 2);
        let result = checked_div(numerator, divisor);
        if divisor.is_zero() {
            prop_assert!(result.is_none());
        } else {
            prop_assert!(result.is_some());
        }
    }

    /// Two candle series sharing an identical prefix but diverging after
    /// index `split` must agree on every `up_to(i)` result for `i <=
    /// split` — the structural mechanism the whole crate relies on to
    /// keep a strategy/backtest from ever seeing future data.
    #[test]
    fn candle_series_up_to_is_blind_to_whatever_comes_after_it(
        shared_deltas in deltas_strategy(30..60),
        tail_a in deltas_strategy(10..30),
        tail_b in deltas_strategy(10..30),
    ) {
        let mut deltas_a = shared_deltas.clone();
        deltas_a.extend(tail_a);
        let mut deltas_b = shared_deltas.clone();
        deltas_b.extend(tail_b);

        let candles_a = build_candles(1_000_000, &deltas_a);
        let candles_b = build_candles(1_000_000, &deltas_b);
        let split = shared_deltas.len();

        let series_a = quant_engine::domain::market::CandleSeries::new(candles_a).unwrap();
        let series_b = quant_engine::domain::market::CandleSeries::new(candles_b).unwrap();

        // `up_to(i)` is inclusive of index `i` (see its doc comment), so
        // the last index whose result can only ever draw from the shared
        // prefix is `split - 1`, not `split` itself.
        for i in 0..split {
            prop_assert_eq!(series_a.up_to(i), series_b.up_to(i));
        }
    }

    /// `calculate_feature_set` is a pure function of its inputs — the
    /// same candle series must always hash to the same
    /// `FeatureSet::deterministic_hash()`, which is what makes the hash
    /// useful as a cross-process/cross-run cache key and as the
    /// contract-test fixture's stability guarantee.
    #[test]
    fn feature_set_hash_is_deterministic_for_identical_candles(deltas in deltas_strategy(60..90)) {
        let candles = build_candles(1_000_000, &deltas);
        let symbol = Symbol::new("BTCUSDT").unwrap();
        let schema_version = quant_engine::domain::feature::FeatureVersion::new("v1").unwrap();
        let regime_detector = DefaultRegimeDetector::new(RegimeThresholds::default(), "v1");
        let quality = quant_engine::domain::market::MarketDataQualityReport {
            total_candles: candles.len(),
            valid_candles: candles.len(),
            duplicate_candles: 0,
            gap_count: 0,
            out_of_order_candles: 0,
            stale_candles: 0,
            incomplete_candles: 0,
            quality_score: quant_engine::domain::shared::Percentage::new(Decimal::ONE),
            warnings: Vec::new(),
        };
        let ctx = FeatureContext {
            candles: &candles,
            order_book: None,
            funding: None,
            open_interest: None,
            previous_open_interest: None,
            news: None,
            strategy_evaluation: None,
        };
        let now = Timestamp::now();

        let a = calculate_feature_set(&ctx, &symbol, Timeframe::M1, schema_version.clone(), &regime_detector, quality.clone(), Id::generate(), now);
        let b = calculate_feature_set(&ctx, &symbol, Timeframe::M1, schema_version, &regime_detector, quality, Id::generate(), now);

        prop_assert_eq!(a.deterministic_hash(), b.deterministic_hash());
    }
}
