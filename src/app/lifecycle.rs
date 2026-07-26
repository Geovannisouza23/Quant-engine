//! Process-level orchestration: observability init (must happen before
//! anything else logs), starting the gRPC/HTTP servers and (when NATS is
//! connected) the two NATS consumers, and a clean exit on Ctrl+C/SIGTERM
//! or if any server task ends on its own.

use std::net::SocketAddr;
use std::sync::Arc;

use crate::application::ports::input::{RegisterOutcomePort, ReloadModelPort};
use crate::config::ObservabilityConfig;
use crate::infrastructure::messaging::nats::{self, Inbox};
use crate::infrastructure::observability::logging::{self, ObservabilityGuard};
use crate::infrastructure::observability::metrics::{self, MetricsHandle};
use crate::interfaces::{consumer, grpc, http};

use super::application::Application;

type BoxError = Box<dyn std::error::Error + Send + Sync>;

pub fn init_observability(
    cfg: &ObservabilityConfig,
) -> Result<(ObservabilityGuard, MetricsHandle), BoxError> {
    let guard = logging::init(cfg)?;
    let handle = metrics::init(cfg)?;
    Ok((guard, handle))
}

/// Runs until a server task ends (error or otherwise) or the process
/// receives a shutdown signal — whichever happens first. Every task
/// raced here is expected to run forever in normal operation. Used by
/// `quant-realtime`: gRPC + HTTP + (if NATS is connected) consumers.
pub async fn run(app: Application) -> Result<(), BoxError> {
    let grpc_addr: SocketAddr = app.settings.grpc.bind_address().parse()?;
    let http_addr: SocketAddr = app.settings.observability.http_bind_address().parse()?;
    maybe_spawn_consumers(&app).await?;
    maybe_spawn_label_job(&app);

    tokio::select! {
        result = grpc::server::serve(grpc_addr, app.grpc_service) => {
            result?;
        }
        result = http::server::serve(http_addr, app.http_state) => {
            result?;
        }
        () = shutdown_signal() => {
            tracing::info!("shutdown signal received");
        }
    }
    Ok(())
}

/// Same shutdown/consumer wiring as [`run`], minus the gRPC server —
/// used by the three worker binaries (see `app::run_worker`).
pub async fn run_worker(app: Application) -> Result<(), BoxError> {
    let http_addr: SocketAddr = app.settings.observability.http_bind_address().parse()?;
    maybe_spawn_consumers(&app).await?;

    tokio::select! {
        result = http::server::serve(http_addr, app.http_state) => {
            result?;
        }
        () = shutdown_signal() => {
            tracing::info!("shutdown signal received");
        }
    }
    Ok(())
}

/// Deliberately called only from [`run`] (`quant-realtime`), never from
/// [`run_worker`]. `DecisionRepository`/`CandleHistory` are in-memory
/// and per-process — only `quant-realtime` actually receives live
/// `EvaluateSignal` calls and creates the `TrainingRecord`s this job
/// labels, so spawning it in a worker would poll a repository that
/// never has anything pending. This mirrors a real, already-latent
/// version of the same problem: the `decision_outcome_received` NATS
/// consumer *does* run in every worker too (`maybe_spawn_consumers`
/// above), and a redelivery landing on a worker instead of
/// `quant-realtime` already fails with "not found" today, for the
/// identical reason.
fn maybe_spawn_label_job(app: &Application) {
    if !app.settings.label.enabled {
        return;
    }
    let job = app.label_pending_decisions.clone();
    let interval = std::time::Duration::from_secs(app.settings.label.check_interval_secs.max(1));
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(interval);
        loop {
            ticker.tick().await;
            let summary = job.run_once().await;
            if summary.labeled > 0 || summary.errors > 0 {
                tracing::info!(
                    candidates = summary.candidates,
                    labeled = summary.labeled,
                    skipped_not_ready = summary.skipped_not_ready,
                    errors = summary.errors,
                    "label_pending_decisions tick"
                );
            }
        }
    });
}

async fn maybe_spawn_consumers(app: &Application) -> Result<(), BoxError> {
    if let Some(jetstream) = app.jetstream.clone() {
        spawn_consumers(
            jetstream,
            &app.settings.nats.stream_prefix,
            app.register_outcome_port.clone(),
            app.reload_model_port.clone(),
            app.redis_dedup.clone(),
        )
        .await?;
    }
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut sigterm) => {
                sigterm.recv().await;
            }
            Err(err) => {
                tracing::error!(error = %err, "failed to install SIGTERM handler; Ctrl+C is still available");
                std::future::pending::<()>().await;
            }
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {}
        () = terminate => {}
    }
}

/// Provisions (or reuses) the JetStream stream/consumers for the two
/// real inbound consumers and drives each in its own background task.
/// Best-effort by design at the call site (`run` propagates a failure
/// here as a startup error only when NATS is connected at all — an
/// operator running without NATS never reaches this function).
async fn spawn_consumers(
    jetstream: async_nats::jetstream::Context,
    stream_prefix: &str,
    register_outcome_port: Arc<dyn RegisterOutcomePort>,
    reload_model_port: Arc<dyn ReloadModelPort>,
    redis_dedup: Option<crate::infrastructure::cache::RedisDedupStore>,
) -> Result<(), BoxError> {
    let stream = nats::get_or_create_stream(&jetstream, stream_prefix).await?;
    let mut inbox = Inbox::default();
    if let Some(redis) = redis_dedup {
        inbox = inbox.with_redis(redis);
    }
    let inbox = Arc::new(inbox);

    let decision_consumer = nats::get_or_create_consumer(
        &stream,
        consumer::decision_outcome_received::DURABLE_NAME,
        consumer::decision_outcome_received::SUBJECT,
    )
    .await?;
    let decision_handler = consumer::decision_outcome_received::handler(register_outcome_port);
    tokio::spawn(nats::run_consumer(
        decision_consumer,
        inbox.clone(),
        decision_handler,
    ));

    let model_consumer = nats::get_or_create_consumer(
        &stream,
        consumer::model_approved::DURABLE_NAME,
        consumer::model_approved::SUBJECT,
    )
    .await?;
    let model_handler = consumer::model_approved::handler(reload_model_port);
    tokio::spawn(nats::run_consumer(model_consumer, inbox, model_handler));

    Ok(())
}
