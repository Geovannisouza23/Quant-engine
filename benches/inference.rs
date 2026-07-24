//! Criterion benchmark for `ModelInference::predict` latency — must
//! clear trading-core's default 5s `QUANT_TIMEOUT` with wide margin.
//!
//! Benchmarks `InMemoryTestModel`, not a real ONNX Runtime session:
//! this environment has no toolchain to produce a valid `.onnx` fixture
//! file and none is vendored into the repo (same gap documented in
//! `tests/model`). This still measures everything *except* the ONNX
//! Runtime `session.run()` call itself — `FeatureSet` construction, the
//! `ModelInference` trait dispatch, prediction struct assembly — which
//! is the part `infrastructure::model::onnx::OnnxModel::predict` shares
//! with every other provider.

use criterion::{Criterion, criterion_group, criterion_main};
use quant_engine::application::ports::output::ModelInference;
use quant_engine::domain::feature::{
    Feature, FeatureName, FeatureSet, FeatureValue, FeatureVersion,
};
use quant_engine::domain::market::{MarketDataQualityReport, Symbol, Timeframe};
use quant_engine::domain::shared::{Id, Percentage, Timestamp};
use quant_engine::infrastructure::model::InMemoryTestModel;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;

fn sample_feature_set() -> FeatureSet {
    FeatureSet {
        feature_set_id: Id::generate(),
        schema_version: FeatureVersion::new("v1").unwrap(),
        symbol: Symbol::new("BTCUSDT").unwrap(),
        timeframe: Timeframe::M1,
        observation_timestamp: Timestamp::now(),
        calculation_timestamp: Timestamp::now(),
        features: FeatureName::ALL
            .iter()
            .map(|name| Feature::present(*name, FeatureValue::Numeric(dec!(0.5))))
            .collect(),
        quality: MarketDataQualityReport {
            total_candles: 100,
            valid_candles: 100,
            duplicate_candles: 0,
            gap_count: 0,
            out_of_order_candles: 0,
            stale_candles: 0,
            incomplete_candles: 0,
            quality_score: Percentage::new(Decimal::ONE),
            warnings: Vec::new(),
        },
        source_data_version: "bench".to_string(),
    }
}

fn bench_predict(c: &mut Criterion) {
    let model =
        InMemoryTestModel::new("bench-model", "1.0.0", FeatureVersion::new("v1").unwrap()).unwrap();
    let features = sample_feature_set();
    c.bench_function("model_inference_predict_in_memory_test_model", |b| {
        b.iter(|| model.predict(std::hint::black_box(&features)).unwrap());
    });
}

criterion_group!(benches, bench_predict);
criterion_main!(benches);
