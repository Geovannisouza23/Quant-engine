//! Integration tests against real Postgres and NATS JetStream containers
//! (via `testcontainers`) — the two infrastructure adapters that were,
//! until now, only ever compiled, never actually run against the real
//! service they target. Needs Docker and opt-in via `RUN_DOCKER_TESTS=1`;
//! `make test-integration` sets that env var. Plain `cargo test` skips
//! these container-backed checks so local/unit loops stay offline-safe.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use rust_decimal_macros::dec;
use testcontainers::ImageExt;
use testcontainers::runners::AsyncRunner;
use testcontainers_modules::nats::{Nats, NatsServerCmd};
use testcontainers_modules::postgres::Postgres;

use quant_engine::application::ports::output::{
    BacktestRecord, BacktestRepository, EventBus, JobStatus, OptimizationRecord,
    OptimizationRepository,
};
use quant_engine::contracts::events::EventEnvelope;
use quant_engine::domain::shared::Id;
use quant_engine::infrastructure::messaging::nats::{
    Inbox, NatsEventBus, get_or_create_consumer, get_or_create_stream, run_consumer,
};
use quant_engine::infrastructure::repository::postgres::PostgresBacktestRepository;

fn docker_tests_disabled(test_name: &str) -> bool {
    if matches!(
        std::env::var("RUN_DOCKER_TESTS").as_deref(),
        Ok("1" | "true" | "TRUE" | "yes" | "YES")
    ) {
        false
    } else {
        eprintln!("skipping {test_name}: set RUN_DOCKER_TESTS=1 to run Docker-backed tests");
        true
    }
}

#[tokio::test]
async fn postgres_backtest_repository_round_trips_against_a_real_database() {
    if docker_tests_disabled("postgres_backtest_repository_round_trips_against_a_real_database") {
        return;
    }

    let container = Postgres::default()
        .with_db_name("quant_engine")
        .with_user("quant")
        .with_password("quant")
        .start()
        .await
        .expect("failed to start the Postgres test container");
    let host = container.get_host().await.unwrap();
    let port = container.get_host_port_ipv4(5432).await.unwrap();
    let url = format!("postgres://quant:quant@{host}:{port}/quant_engine");

    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(5)
        .connect(&url)
        .await
        .expect("failed to connect to the test Postgres instance");
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("migrations must apply cleanly");

    let repo = PostgresBacktestRepository::new(pool);
    let backtest_id = Id::generate();

    // Not found before it's ever saved.
    assert!(
        BacktestRepository::get(&repo, backtest_id)
            .await
            .unwrap()
            .is_none()
    );

    let now = quant_engine::domain::shared::Timestamp::now();
    let initial = BacktestRecord {
        backtest_id,
        status: JobStatus::Queued,
        result: None,
        error_message: None,
        candles_processed: 0,
        total_candles: 1000,
        trades_so_far: 0,
        created_at: now,
        completed_at: None,
    };
    BacktestRepository::save(&repo, &initial).await.unwrap();

    let fetched = BacktestRepository::get(&repo, backtest_id)
        .await
        .unwrap()
        .expect("just saved");
    assert_eq!(fetched.status, JobStatus::Queued);
    assert_eq!(fetched.total_candles, 1000);
    assert_eq!(fetched.candles_processed, 0);

    // `update_progress` + a second `save` (upsert via ON CONFLICT) both
    // mutate the same row rather than creating a new one.
    repo.update_progress(backtest_id, 500, 3).await.unwrap();
    let mid = BacktestRepository::get(&repo, backtest_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(mid.candles_processed, 500);
    assert_eq!(mid.trades_so_far, 3);

    let mut completed = mid.clone();
    completed.status = JobStatus::Completed;
    completed.completed_at = Some(now);
    BacktestRepository::save(&repo, &completed).await.unwrap();
    let final_record = BacktestRepository::get(&repo, backtest_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(final_record.status, JobStatus::Completed);
    assert!(final_record.completed_at.is_some());

    // `PostgresBacktestRepository` also implements `OptimizationRepository`
    // against a separate table — exercise that side too.
    let optimization_id = Id::generate();
    let optimization_record = OptimizationRecord {
        optimization_id,
        status: JobStatus::Running,
        result: None,
        error_message: None,
        iterations_evaluated: 10,
        total_iterations: 100,
        created_at: now,
        completed_at: None,
    };
    OptimizationRepository::save(&repo, &optimization_record)
        .await
        .unwrap();
    let fetched_optimization = OptimizationRepository::get(&repo, optimization_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(fetched_optimization.status, JobStatus::Running);
    assert_eq!(fetched_optimization.iterations_evaluated, 10);
}

#[tokio::test]
async fn nats_event_bus_publishes_and_a_real_consumer_receives_it() {
    if docker_tests_disabled("nats_event_bus_publishes_and_a_real_consumer_receives_it") {
        return;
    }

    let nats_cmd = NatsServerCmd::default().with_jetstream();
    let container = Nats::default()
        .with_cmd(&nats_cmd)
        .start()
        .await
        .expect("failed to start the NATS test container");
    let host = container.get_host().await.unwrap();
    let port = container.get_host_port_ipv4(4222).await.unwrap();
    let url = format!("{host}:{port}");

    let client = async_nats::connect(&url)
        .await
        .expect("failed to connect to the test NATS instance");
    let context = async_nats::jetstream::new(client);
    let stream = get_or_create_stream(&context, "quanttest")
        .await
        .expect("stream provisioning must succeed");
    let consumer = get_or_create_consumer(
        &stream,
        "integration-test-consumer",
        "quanttest.backtest.*.events",
    )
    .await
    .expect("consumer provisioning must succeed");

    let received: Arc<Mutex<Vec<EventEnvelope<serde_json::Value>>>> =
        Arc::new(Mutex::new(Vec::new()));
    let received_clone = received.clone();
    let inbox = Arc::new(Inbox::default());
    tokio::spawn(run_consumer(consumer, inbox, move |envelope| {
        let received = received_clone.clone();
        async move {
            received.lock().unwrap().push(envelope);
            Ok(())
        }
    }));

    let bus = NatsEventBus::new(context, "quanttest");
    let backtest_id = "bt-integration-1";
    let event = EventEnvelope::new(
        "BacktestCompleted",
        1,
        backtest_id,
        "backtest",
        1,
        format!("{backtest_id}-completed-1"),
        chrono::Utc::now(),
        serde_json::json!({ "backtest_id": backtest_id, "total_trades": 5, "net_profit": dec!(123.45).to_string() }),
    );
    bus.publish(event)
        .await
        .expect("publish must succeed against a real JetStream server");

    let mut attempts = 0;
    loop {
        if !received.lock().unwrap().is_empty() || attempts >= 50 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
        attempts += 1;
    }

    let received = received.lock().unwrap();
    assert_eq!(
        received.len(),
        1,
        "the consumer should have received exactly one event"
    );
    assert_eq!(received[0].event_type, "BacktestCompleted");
    assert_eq!(received[0].aggregate_id, backtest_id);
    assert_eq!(received[0].payload["total_trades"], 5);
}
