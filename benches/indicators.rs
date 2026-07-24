//! Criterion benchmarks for `domain::indicator` @ 1k/10k/100k candles.

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use quant_engine::domain::indicator::{Atr, Ema, Indicator, Rsi};
use quant_engine::domain::market::{Candle, Symbol, Timeframe};
use quant_engine::domain::shared::{Price, Quantity, Timestamp};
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

fn bench_rsi(c: &mut Criterion) {
    let mut group = c.benchmark_group("rsi_14");
    for size in [1_000usize, 10_000, 100_000] {
        let candles = build_candles(size);
        let rsi = Rsi::new(14).unwrap();
        group.bench_with_input(BenchmarkId::from_parameter(size), &candles, |b, candles| {
            b.iter(|| rsi.compute(std::hint::black_box(candles)).unwrap());
        });
    }
    group.finish();
}

fn bench_atr(c: &mut Criterion) {
    let mut group = c.benchmark_group("atr_14");
    for size in [1_000usize, 10_000, 100_000] {
        let candles = build_candles(size);
        let atr = Atr::new(14).unwrap();
        group.bench_with_input(BenchmarkId::from_parameter(size), &candles, |b, candles| {
            b.iter(|| atr.compute(std::hint::black_box(candles)).unwrap());
        });
    }
    group.finish();
}

fn bench_ema(c: &mut Criterion) {
    let mut group = c.benchmark_group("ema_20");
    for size in [1_000usize, 10_000, 100_000] {
        let candles = build_candles(size);
        let ema = Ema::new(20).unwrap();
        group.bench_with_input(BenchmarkId::from_parameter(size), &candles, |b, candles| {
            b.iter(|| ema.compute(std::hint::black_box(candles)).unwrap());
        });
    }
    group.finish();
}

criterion_group!(benches, bench_rsi, bench_atr, bench_ema);
criterion_main!(benches);
