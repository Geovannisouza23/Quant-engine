//! Composition root. This is the *only* place concrete adapters
//! (infrastructure) are wired into application use cases and handed to
//! interfaces — domain and application never construct a concrete
//! adapter themselves.

pub mod application;
pub mod lifecycle;
pub mod modules;
pub mod providers;

/// Entry point for `quant-realtime` (and the unified CLI's `realtime`
/// subcommand): serves gRPC (all 15 RPCs) and HTTP
/// (health/ready/metrics), plus the two NATS consumers when NATS is
/// connected. `anyhow` is used here and only here (and in
/// `run_worker`/`src/bin/*`/`src/main.rs`) per the crate's rule that
/// nothing below the composition root touches it.
pub async fn run_realtime() -> anyhow::Result<()> {
    let settings = crate::config::load()?;
    let (guard, metrics_handle) = lifecycle::init_observability(&settings.observability)
        .map_err(|err| anyhow::anyhow!(err))?;

    let outcome = async {
        let application = application::bootstrap(settings, metrics_handle).await?;
        lifecycle::run(application)
            .await
            .map_err(|err| anyhow::anyhow!(err))
    }
    .await;

    guard.shutdown();
    outcome
}

/// Entry point for `quant-backtest-worker`/`quant-feature-worker`/
/// `quant-optimizer-worker`. Today all three run the same generic
/// worker: HTTP health/ready/metrics plus the two NATS consumers, no
/// gRPC surface — `RunBacktest`/`RunOptimization`/`ExportDataset`
/// already execute in-process inside `quant-realtime`'s gRPC handlers
/// (see the doc comment on `application::ports::output::
/// BacktestRepository`), so there is currently no per-job-kind work for
/// a dedicated worker to pick up. These binaries exist as the process
/// boundary the deployment topology calls for and as the place that
/// per-kind specialization (a real out-of-process job queue) would land
/// if `ResourceScheduler`'s single-process semaphore ever needs to
/// become a multi-process one.
pub async fn run_worker() -> anyhow::Result<()> {
    let settings = crate::config::load()?;
    let (guard, metrics_handle) = lifecycle::init_observability(&settings.observability)
        .map_err(|err| anyhow::anyhow!(err))?;

    let outcome = async {
        let application = application::bootstrap(settings, metrics_handle).await?;
        lifecycle::run_worker(application)
            .await
            .map_err(|err| anyhow::anyhow!(err))
    }
    .await;

    guard.shutdown();
    outcome
}
