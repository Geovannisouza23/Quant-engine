//! Criterion benchmark for `domain::backtest::engine::BacktestEngine`
//! end to end (strategy evaluation + execution + metrics) @ 10k/100k
//! candles.

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use quant_engine::domain::backtest::{
    BacktestConfiguration, BacktestEngine, ConservativeExecution, FeeRate, InitialCapital,
    NeverCancelled, NoopProgress, Slippage,
};
use quant_engine::domain::market::{Candle, CandleSeries, Symbol, Timeframe};
use quant_engine::domain::services::{
    AtrStop, DefaultRegimeDetector, RegimeThresholds, RiskRewardTarget,
};
use quant_engine::domain::shared::{Percentage, Price, Quantity, Timestamp};
use quant_engine::domain::strategy::StrategyParams;
use quant_engine::domain::strategy::momentum::MomentumStrategy;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;

fn build_candles(n: usize) -> Vec<Candle> {
    let symbol = Symbol::new("BTCUSDT").unwrap();
    let mut price = dec!(30000);
    let mut candles = Vec::with_capacity(n);
    for i in 0..n {
        let delta = Decimal::from((i as i64 * 37) % 200 - 100) * dec!(0.01) + dec!(0.3);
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

fn bench_backtest_engine(c: &mut Criterion) {
    let mut group = c.benchmark_group("backtest_engine_momentum");
    group.sample_size(10);
    for size in [10_000usize, 100_000] {
        let series = CandleSeries::new(build_candles(size)).unwrap();
        let strategy = MomentumStrategy::new(
            Box::new(AtrStop {
                period: 14,
                multiplier: dec!(2),
            }),
            Box::new(RiskRewardTarget { ratio: dec!(2) }),
        );
        let execution_model = ConservativeExecution;
        let regime_detector = DefaultRegimeDetector::new(RegimeThresholds::default(), "v1");
        let config = BacktestConfiguration {
            symbol: Symbol::new("BTCUSDT").unwrap(),
            timeframe: Timeframe::M1,
            initial_capital: InitialCapital::new(Price::new(dec!(10000)).unwrap()),
            fee_rate: FeeRate::new(Percentage::new(dec!(0.001))).unwrap(),
            slippage: Slippage::new(Percentage::new(dec!(0.0005))).unwrap(),
            allow_short: false,
            risk_per_trade: Percentage::new(dec!(0.02)),
        };
        let params = StrategyParams::default();

        group.bench_with_input(BenchmarkId::from_parameter(size), &series, |b, series| {
            b.iter(|| {
                let engine = BacktestEngine::new(
                    &strategy,
                    &execution_model,
                    &regime_detector,
                    &config,
                    params.clone(),
                );
                engine
                    .run(
                        std::hint::black_box(series),
                        &NeverCancelled,
                        &mut NoopProgress,
                    )
                    .unwrap()
            });
        });
    }
    group.finish();
}

criterion_group!(benches, bench_backtest_engine);
criterion_main!(benches);
