//! In-process contract tests: call `QuantEngineGrpcService`'s trait
//! methods directly (no network, no `tonic::transport::Server`) against
//! a fully-bootstrapped `Application` — the same composition root
//! `quant-realtime` uses, wired entirely to in-memory fallbacks (NATS/
//! Postgres are configured `required = false`, so `bootstrap` never
//! needs either service to actually be running). This exercises the
//! real request/response pipeline — `interfaces::grpc::mapper` ->
//! `application::usecase` -> `interfaces::grpc::mapper` — end to end for
//! each RPC, which is what makes it a contract test rather than a unit
//! test of any one layer.
//!
//! Deliberately not attempted here: dumping these responses to
//! committed JSON fixture files for the Go team. Every response
//! contains a freshly generated UUID and `Timestamp::now()`, so a
//! byte-for-byte "golden file" would never be stable across runs; the
//! assertions below are the shareable contract instead (they describe
//! exactly what a Go client can rely on).

use std::time::Duration;

use quant_engine::app::application;
use quant_engine::config::Settings;
use quant_engine::contracts::grpc::quant::v1 as pb;
use quant_engine::contracts::grpc::quant::v1::quant_engine_service_server::QuantEngineService;
use quant_engine::infrastructure::observability::metrics;

/// `nats.required`/`database.required` default to `false`, so
/// `bootstrap` never blocks on a live service being reachable — but it
/// still *tries* NATS once before falling back, so a short timeout keeps
/// this test suite fast in an environment with no NATS running.
async fn bootstrap_offline() -> application::Application {
    let mut settings = Settings::default();
    settings.nats.connect_timeout_secs = 1;
    settings.observability.log_level = "error".to_string();
    let metrics_handle =
        metrics::init(&settings.observability).expect("metrics init never fails offline");
    application::bootstrap(settings, metrics_handle)
        .await
        .expect("bootstrap must succeed fully offline")
}

fn sample_candle(minute: i64, close: &str) -> pb::Candle {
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
        open: close.to_string(),
        high: format!("{}", close.parse::<f64>().unwrap() + 5.0),
        low: format!("{}", close.parse::<f64>().unwrap() - 5.0),
        close: close.to_string(),
        volume: "10".to_string(),
        closed: true,
    }
}

fn sample_candles(count: i64) -> Vec<pb::Candle> {
    (0..count)
        .map(|i| sample_candle(i, &format!("{}", 30_000.0 + i as f64)))
        .collect()
}

#[tokio::test]
async fn evaluate_signal_calculate_features_and_analyze_regime_share_one_realtime_pipeline() {
    let app = bootstrap_offline().await;
    let candles = sample_candles(260);

    let signal_request = tonic::Request::new(pb::EvaluateSignalRequest {
        request_id: "req-1".to_string(),
        correlation_id: String::new(),
        symbol: "BTCUSDT".to_string(),
        timeframe: "1m".to_string(),
        candles: candles.clone(),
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
    let signal_response = app
        .grpc_service
        .evaluate_signal(signal_request)
        .await
        .expect("EvaluateSignal must succeed")
        .into_inner();
    assert!(
        !signal_response.signal_id.is_empty(),
        "a signal_id must always be assigned"
    );
    assert!(
        signal_response.action == pb::Action::Buy as i32
            || signal_response.action == pb::Action::Sell as i32
            || signal_response.action == pb::Action::Hold as i32,
        "action must be one of BUY/SELL/HOLD, got {}",
        signal_response.action
    );
    if signal_response.action != pb::Action::Hold as i32 {
        assert!(
            !signal_response.entry_price.is_empty(),
            "an actionable signal must carry an entry price"
        );
        assert!(
            !signal_response.stop_price.is_empty(),
            "an actionable signal must carry a stop price"
        );
        assert!(
            !signal_response.target_price.is_empty(),
            "an actionable signal must carry a target price"
        );
    }

    let features_request = tonic::Request::new(pb::CalculateFeaturesRequest {
        request_id: "req-2".to_string(),
        symbol: "BTCUSDT".to_string(),
        timeframe: "1m".to_string(),
        candles: candles.clone(),
        order_book: None,
        funding: None,
        open_interest: None,
        news_context: None,
        feature_schema_version: String::new(),
    });
    let features_response = app
        .grpc_service
        .calculate_features(features_request)
        .await
        .expect("CalculateFeatures must succeed")
        .into_inner();
    assert_eq!(
        features_response.features.len(),
        34,
        "the v1 schema defines exactly 34 features"
    );
    assert!(!features_response.deterministic_hash.is_empty());

    let regime_request = tonic::Request::new(pb::AnalyzeMarketRegimeRequest {
        request_id: "req-3".to_string(),
        symbol: "BTCUSDT".to_string(),
        timeframe: "1m".to_string(),
        candles,
    });
    let regime_response = app
        .grpc_service
        .analyze_market_regime(regime_request)
        .await
        .expect("AnalyzeMarketRegime must succeed")
        .into_inner();
    assert_ne!(regime_response.regime, pb::MarketRegime::Unspecified as i32);
}

#[tokio::test]
async fn validate_strategy_rejects_unknown_names_and_accepts_registered_ones() {
    let app = bootstrap_offline().await;

    let unknown = tonic::Request::new(pb::ValidateStrategyRequest {
        strategy_name: "does-not-exist".to_string(),
        strategy_version: "1.0.0".to_string(),
        params: Default::default(),
    });
    let unknown_response = app
        .grpc_service
        .validate_strategy(unknown)
        .await
        .expect("ValidateStrategy itself never errors")
        .into_inner();
    assert!(!unknown_response.valid);
    assert!(!unknown_response.errors.is_empty());

    let known = tonic::Request::new(pb::ValidateStrategyRequest {
        strategy_name: "momentum".to_string(),
        strategy_version: "1.0.0".to_string(),
        params: Default::default(),
    });
    let known_response = app
        .grpc_service
        .validate_strategy(known)
        .await
        .expect("ValidateStrategy itself never errors")
        .into_inner();
    assert!(known_response.valid);
    assert!(known_response.minimum_candles > 0);
}

#[tokio::test]
async fn run_backtest_then_get_backtest_result_reaches_a_terminal_status() {
    let app = bootstrap_offline().await;
    let candles = sample_candles(300);

    let run_request = tonic::Request::new(pb::RunBacktestRequest {
        request_id: "bt-req-1".to_string(),
        config: Some(pb::BacktestConfig {
            symbol: "BTCUSDT".to_string(),
            timeframe: "1m".to_string(),
            strategy_name: "momentum".to_string(),
            strategy_version: "1.0.0".to_string(),
            strategy_params: Default::default(),
            initial_capital: "10000".to_string(),
            fee_rate: "0.001".to_string(),
            slippage: "0.0005".to_string(),
            execution_model: pb::ExecutionModel::Conservative as i32,
            start_at: None,
            end_at: None,
            allow_short: false,
            model_name: String::new(),
            model_version: String::new(),
            generate_training_records: false,
        }),
        candles,
    });
    let run_response = app
        .grpc_service
        .run_backtest(run_request)
        .await
        .expect("RunBacktest must succeed")
        .into_inner();
    assert!(!run_response.backtest_id.is_empty());
    assert_eq!(run_response.status, pb::JobStatus::Queued as i32);

    // The backtest runs in-process via `TaskExecutor::spawn_background` —
    // poll `GetBacktestResult` until it leaves QUEUED/RUNNING, bounded so
    // a real regression here fails the test instead of hanging forever.
    let mut last_status = run_response.status;
    for _ in 0..100 {
        let get_request = tonic::Request::new(pb::GetBacktestResultRequest {
            backtest_id: run_response.backtest_id.clone(),
        });
        let result = app
            .grpc_service
            .get_backtest_result(get_request)
            .await
            .expect("GetBacktestResult must succeed")
            .into_inner();
        last_status = result.status;
        if last_status == pb::JobStatus::Completed as i32
            || last_status == pb::JobStatus::Failed as i32
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(
        last_status == pb::JobStatus::Completed as i32
            || last_status == pb::JobStatus::Failed as i32,
        "backtest did not reach a terminal status in time (last status: {last_status})"
    );
}

#[tokio::test]
async fn model_metadata_and_reload_report_no_active_model_when_inference_is_disabled() {
    let app = bootstrap_offline().await; // default inference.provider = disabled, empty registry

    let metadata_request = tonic::Request::new(pb::GetModelMetadataRequest {
        model_name: "primary".to_string(),
        model_version: String::new(),
    });
    let metadata_result = app.grpc_service.get_model_metadata(metadata_request).await;
    assert!(
        metadata_result.is_err(),
        "no model is registered, so this must fail rather than fabricate metadata"
    );

    let reload_request = tonic::Request::new(pb::ReloadApprovedModelRequest {
        model_name: "primary".to_string(),
        stage: "PRODUCTION".to_string(),
    });
    let reload_response = app
        .grpc_service
        .reload_approved_model(reload_request)
        .await
        .expect("ReloadApprovedModel itself never errors")
        .into_inner();
    assert!(
        !reload_response.reloaded,
        "nothing should be reloadable against an empty registry"
    );
    assert!(!reload_response.message.is_empty());
}
