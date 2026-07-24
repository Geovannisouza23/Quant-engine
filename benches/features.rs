//! Criterion benchmarks for `domain::services::calculate_feature_set` @
//! 1k/100k candles, plus `FeatureSet::deterministic_hash`.

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use quant_engine::domain::feature::{FeatureContext, FeatureVersion};
use quant_engine::domain::market::{Candle, MarketDataQualityReport, Symbol, Timeframe};
use quant_engine::domain::services::{
    DefaultRegimeDetector, RegimeThresholds, calculate_feature_set,
};
use quant_engine::domain::shared::{Id, Percentage, Price, Quantity, Timestamp};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;

fn build_candles(n: usize) -> Vec<Candle> {
    let symbol = Symbol::new("BTCUSDT").unwrap();
    let mut price = dec!(30000);
    let mut candles = Vec::with_capacity(n);
    for i in 0..n {
        let delta = Decimal::from((i as i64 * 37) % 200 - 100) * dec!(0.01);
        let close = (price + delta).max(dec!(1));
        let open = price;
        let high = open.max(close) + dec!(1);
        let low = (open.min(close) - dec!(1)).max(dec!(0.01));
        let open_time = Timestamp::new(chrono::DateTime::from_timestamp(i as i64 * 60, 0).unwrap());
        let close_time =
            Timestamp::new(chrono::DateTime::from_timestamp((i as i64 + 1) * 60, 0).unwrap());
        candles.push(
            Candle::new(
                symbol.clone(),
                Timeframe::M1,
                open_time,
                close_time,
                Price::new(open).unwrap(),
                Price::new(high).unwrap(),
                Price::new(low).unwrap(),
                Price::new(close).unwrap(),
                Quantity::new(dec!(10)).unwrap(),
                true,
            )
            .unwrap(),
        );
        price = close;
    }
    candles
}

fn bench_calculate_feature_set(c: &mut Criterion) {
    let mut group = c.benchmark_group("calculate_feature_set");
    let symbol = Symbol::new("BTCUSDT").unwrap();
    let schema_version = FeatureVersion::new("v1").unwrap();
    let regime_detector = DefaultRegimeDetector::new(RegimeThresholds::default(), "v1");
    for size in [1_000usize, 100_000] {
        let candles = build_candles(size);
        let quality = MarketDataQualityReport {
            total_candles: candles.len(),
            valid_candles: candles.len(),
            duplicate_candles: 0,
            gap_count: 0,
            out_of_order_candles: 0,
            stale_candles: 0,
            incomplete_candles: 0,
            quality_score: Percentage::new(Decimal::ONE),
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
        group.bench_with_input(BenchmarkId::from_parameter(size), &ctx, |b, ctx| {
            b.iter(|| {
                calculate_feature_set(
                    std::hint::black_box(ctx),
                    &symbol,
                    Timeframe::M1,
                    schema_version.clone(),
                    &regime_detector,
                    quality.clone(),
                    Id::generate(),
                    Timestamp::now(),
                )
            });
        });
    }
    group.finish();
}

fn bench_feature_set_hash(c: &mut Criterion) {
    let symbol = Symbol::new("BTCUSDT").unwrap();
    let schema_version = FeatureVersion::new("v1").unwrap();
    let regime_detector = DefaultRegimeDetector::new(RegimeThresholds::default(), "v1");
    let candles = build_candles(1_000);
    let quality = MarketDataQualityReport {
        total_candles: candles.len(),
        valid_candles: candles.len(),
        duplicate_candles: 0,
        gap_count: 0,
        out_of_order_candles: 0,
        stale_candles: 0,
        incomplete_candles: 0,
        quality_score: Percentage::new(Decimal::ONE),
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
    let feature_set = calculate_feature_set(
        &ctx,
        &symbol,
        Timeframe::M1,
        schema_version,
        &regime_detector,
        quality,
        Id::generate(),
        Timestamp::now(),
    );
    c.bench_function("feature_set_deterministic_hash_34_features", |b| {
        b.iter(|| std::hint::black_box(&feature_set).deterministic_hash());
    });
}

criterion_group!(benches, bench_calculate_feature_set, bench_feature_set_hash);
criterion_main!(benches);
