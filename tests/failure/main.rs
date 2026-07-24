//! Failure-mode tests: every one of these inputs is invalid, missing,
//! or hits a disabled/empty dependency on purpose. The contract under
//! test is "the RPC returns a well-formed `tonic::Status` with the
//! right code", never a panic, a hang, or a fabricated success — using
//! the same in-process `QuantEngineGrpcService` bootstrap as
//! `tests/contract`.

use tonic::Code;

use quant_engine::app::application;
use quant_engine::config::Settings;
use quant_engine::contracts::grpc::quant::v1 as pb;
use quant_engine::contracts::grpc::quant::v1::quant_engine_service_server::QuantEngineService;
use quant_engine::infrastructure::observability::metrics;

async fn bootstrap_offline() -> application::Application {
    let mut settings = Settings::default();
    settings.nats.connect_timeout_secs = 1;
    let metrics_handle =
        metrics::init(&settings.observability).expect("metrics init never fails offline");
    application::bootstrap(settings, metrics_handle)
        .await
        .expect("bootstrap must succeed fully offline")
}

fn sample_candle(minute: i64) -> pb::Candle {
    pb::Candle {
        symbol: "BTCUSDT".to_string(),
        timeframe: "1m".to_string(),
        open_time: Some(prost_types::Timestamp {
            seconds: minute * 60,
            nanos: 0,
        }),
        close_time: Some(prost_types::Timestamp {
            seconds: (minute + 1) * 60,
            nanos: 0,
        }),
        open: "30000".to_string(),
        high: "30010".to_string(),
        low: "29990".to_string(),
        close: "30005".to_string(),
        volume: "10".to_string(),
        closed: true,
    }
}

#[tokio::test]
async fn evaluate_signal_rejects_a_blank_symbol_instead_of_panicking() {
    let app = bootstrap_offline().await;
    let request = tonic::Request::new(pb::EvaluateSignalRequest {
        request_id: "req-1".to_string(),
        correlation_id: String::new(),
        symbol: String::new(),
        timeframe: "1m".to_string(),
        candles: vec![sample_candle(0)],
        order_book: None,
        funding: None,
        open_interest: None,
        news_context: None,
        requested_strategies: Vec::new(),
        params: Default::default(),
        requested_model: String::new(),
        inference_mode: pb::InferenceMode::Disabled as i32,
        deadline: None,
        requested_at: None,
    });
    let status = app
        .grpc_service
        .evaluate_signal(request)
        .await
        .expect_err("a blank symbol must be rejected");
    assert_eq!(status.code(), Code::InvalidArgument);
}

#[tokio::test]
async fn evaluate_signal_rejects_a_candle_payload_above_the_configured_limit() {
    let mut settings = Settings::default();
    settings.nats.connect_timeout_secs = 1;
    settings.security.max_candles_per_request = 5;
    let metrics_handle = metrics::init(&settings.observability).unwrap();
    let app = application::bootstrap(settings, metrics_handle)
        .await
        .unwrap();

    let request = tonic::Request::new(pb::EvaluateSignalRequest {
        request_id: "req-2".to_string(),
        correlation_id: String::new(),
        symbol: "BTCUSDT".to_string(),
        timeframe: "1m".to_string(),
        candles: (0..10).map(sample_candle).collect(),
        order_book: None,
        funding: None,
        open_interest: None,
        news_context: None,
        requested_strategies: Vec::new(),
        params: Default::default(),
        requested_model: String::new(),
        inference_mode: pb::InferenceMode::Disabled as i32,
        deadline: None,
        requested_at: None,
    });
    let status = app
        .grpc_service
        .evaluate_signal(request)
        .await
        .expect_err("an oversized candle payload must be rejected");
    assert_eq!(status.code(), Code::InvalidArgument);
}

#[tokio::test]
async fn run_backtest_rejects_a_request_with_no_config() {
    let app = bootstrap_offline().await;
    let request = tonic::Request::new(pb::RunBacktestRequest {
        request_id: "req-3".to_string(),
        config: None,
        candles: vec![sample_candle(0)],
    });
    let status = app
        .grpc_service
        .run_backtest(request)
        .await
        .expect_err("a missing config must be rejected");
    assert_eq!(status.code(), Code::InvalidArgument);
}

#[tokio::test]
async fn get_backtest_result_reports_not_found_for_an_unknown_id() {
    let app = bootstrap_offline().await;
    let request = tonic::Request::new(pb::GetBacktestResultRequest {
        backtest_id: uuid::Uuid::new_v4().to_string(),
    });
    let status = app
        .grpc_service
        .get_backtest_result(request)
        .await
        .expect_err("an unknown backtest_id must be reported as not found");
    assert_eq!(status.code(), Code::NotFound);
}

#[tokio::test]
async fn get_optimization_result_reports_not_found_for_an_unknown_id() {
    let app = bootstrap_offline().await;
    let request = tonic::Request::new(pb::GetOptimizationResultRequest {
        optimization_id: uuid::Uuid::new_v4().to_string(),
    });
    let status = app
        .grpc_service
        .get_optimization_result(request)
        .await
        .expect_err("an unknown optimization_id must be reported as not found");
    assert_eq!(status.code(), Code::NotFound);
}

#[tokio::test]
async fn register_decision_outcome_reports_not_found_for_a_decision_that_was_never_created() {
    let app = bootstrap_offline().await;
    let request = tonic::Request::new(pb::RegisterDecisionOutcomeRequest {
        decision_id: uuid::Uuid::new_v4().to_string(),
        order_created: true,
        executed: true,
        rejection_reason: String::new(),
        entry_price: "30000".to_string(),
        exit_price: "30100".to_string(),
        quantity: "1".to_string(),
        fees: "1".to_string(),
        slippage: "0".to_string(),
        pnl: "100".to_string(),
        exit_reason: "TARGET".to_string(),
        entry_at: None,
        exit_at: None,
    });
    let status = app
        .grpc_service
        .register_decision_outcome(request)
        .await
        .expect_err(
            "an outcome for a decision that was never recorded must fail, not fabricate a record",
        );
    assert_eq!(status.code(), Code::NotFound);
}

#[tokio::test]
async fn evaluate_model_fails_cleanly_when_inference_is_disabled() {
    let app = bootstrap_offline().await; // default inference.provider = disabled
    let request = tonic::Request::new(pb::EvaluateModelRequest {
        request_id: "req-4".to_string(),
        model_name: "primary".to_string(),
        model_version: String::new(),
        features: Vec::new(),
        feature_schema_version: "v1".to_string(),
    });
    let status =
        app.grpc_service.evaluate_model(request).await.expect_err(
            "inference is disabled, so this must fail rather than fabricate a prediction",
        );
    assert_eq!(status.code(), Code::Unavailable);
}

#[tokio::test]
async fn analyze_market_regime_rejects_an_empty_candle_list() {
    let app = bootstrap_offline().await;
    let request = tonic::Request::new(pb::AnalyzeMarketRegimeRequest {
        request_id: "req-5".to_string(),
        symbol: "BTCUSDT".to_string(),
        timeframe: "1m".to_string(),
        candles: Vec::new(),
    });
    let status = app
        .grpc_service
        .analyze_market_regime(request)
        .await
        .expect_err("an empty candle series must be rejected");
    assert_eq!(status.code(), Code::InvalidArgument);
}
