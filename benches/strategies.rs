//! Criterion benchmarks for `domain::strategy` (Momentum/Ensemble) @ 1k
//! candles.

use std::sync::Arc;

use criterion::{Criterion, criterion_group, criterion_main};
use quant_engine::domain::market::{
    Candle, MarketDataQualityReport, MarketRegime, MarketSnapshot, Symbol, Timeframe,
};
use quant_engine::domain::services::{AtrStop, RiskRewardTarget};
use quant_engine::domain::shared::{Percentage, Price, Quantity, Timestamp};
use quant_engine::domain::signal::Confidence;
use quant_engine::domain::strategy::ensemble::{EnsembleStrategy, WeightedStrategy};
use quant_engine::domain::strategy::momentum::MomentumStrategy;
use quant_engine::domain::strategy::trend_following::TrendFollowingStrategy;
use quant_engine::domain::strategy::{StrategyContext, StrategyParams, TradingStrategy};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;

fn build_candles(n: usize) -> Vec<Candle> {
    let symbol = Symbol::new("BTCUSDT").unwrap();
    let mut price = dec!(30000);
    let mut candles = Vec::with_capacity(n);
    for i in 0..n {
        let delta = Decimal::from((i as i64 * 37) % 200 - 100) * dec!(0.01) + dec!(0.5);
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

fn empty_quality(n: usize) -> MarketDataQualityReport {
    MarketDataQualityReport {
        total_candles: n,
        valid_candles: n,
        duplicate_candles: 0,
        gap_count: 0,
        out_of_order_candles: 0,
        stale_candles: 0,
        incomplete_candles: 0,
        quality_score: Percentage::new(Decimal::ONE),
        warnings: Vec::new(),
    }
}

fn bench_momentum(c: &mut Criterion) {
    let candles = build_candles(1_000);
    let strategy = MomentumStrategy::new(
        Box::new(AtrStop {
            period: 14,
            multiplier: dec!(2),
        }),
        Box::new(RiskRewardTarget { ratio: dec!(2) }),
    );
    let snapshot = MarketSnapshot {
        candles: &candles,
        quality: empty_quality(candles.len()),
        regime: MarketRegime::TrendingUp,
        order_book: None,
        funding: None,
        open_interest: None,
    };
    let params = StrategyParams::default();
    let context = StrategyContext {
        snapshot: &snapshot,
        recent_events: &[],
        params: &params,
    };
    c.bench_function("momentum_strategy_1k_candles", |b| {
        b.iter(|| strategy.evaluate(std::hint::black_box(&context)).unwrap());
    });
}

fn bench_ensemble(c: &mut Criterion) {
    let candles = build_candles(1_000);
    let momentum: Arc<dyn TradingStrategy> = Arc::new(MomentumStrategy::new(
        Box::new(AtrStop {
            period: 14,
            multiplier: dec!(2),
        }),
        Box::new(RiskRewardTarget { ratio: dec!(2) }),
    ));
    let trend: Arc<dyn TradingStrategy> = Arc::new(TrendFollowingStrategy::new(
        Box::new(AtrStop {
            period: 14,
            multiplier: dec!(2),
        }),
        Box::new(RiskRewardTarget { ratio: dec!(2) }),
    ));
    let ensemble = EnsembleStrategy::new(
        vec![
            WeightedStrategy {
                strategy: momentum,
                weight: dec!(0.5),
            },
            WeightedStrategy {
                strategy: trend,
                weight: dec!(0.5),
            },
        ],
        Confidence::new(dec!(0.2)).unwrap(),
        dec!(0.9),
    );
    let snapshot = MarketSnapshot {
        candles: &candles,
        quality: empty_quality(candles.len()),
        regime: MarketRegime::TrendingUp,
        order_book: None,
        funding: None,
        open_interest: None,
    };
    let params = StrategyParams::default();
    let context = StrategyContext {
        snapshot: &snapshot,
        recent_events: &[],
        params: &params,
    };
    c.bench_function("ensemble_strategy_1k_candles_2_members", |b| {
        b.iter(|| ensemble.evaluate(std::hint::black_box(&context)).unwrap());
    });
}

criterion_group!(benches, bench_momentum, bench_ensemble);
criterion_main!(benches);
