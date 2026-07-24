use async_trait::async_trait;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ExecutorError {
    #[error("blocking task panicked: {0}")]
    Panicked(String),
    #[error("blocking task pool is saturated")]
    Saturated,
}

/// The seam that keeps CPU-bound work (backtests, feature batches, ONNX
/// inference) off the async reactor. `run_blocking`'s closure runs on a
/// dedicated blocking thread pool
/// (`infrastructure::execution::TokioTaskExecutor` wraps
/// `tokio::task::spawn_blocking`) — callers in `application::usecase`
/// never call `spawn_blocking` themselves, which is what keeps
/// `application` free of a direct Tokio dependency on that specific API
/// surface.
///
/// This trait's method is generic, which makes it **not** object-safe on
/// purpose — every `ModelInference` provider (Phase 33) and every heavy
/// use case goes through it uniformly via a generic type parameter
/// (`UseCase<E: TaskExecutor>`), not `Arc<dyn TaskExecutor>`; the
/// composition root monomorphizes one concrete executor per binary.
#[async_trait]
pub trait TaskExecutor: Send + Sync + 'static {
    async fn run_blocking<F, R>(&self, f: F) -> Result<R, ExecutorError>
    where
        F: FnOnce() -> R + Send + 'static,
        R: Send + 'static;

    /// Fire-and-forget: starts an async job (typically one whose body
    /// itself calls `run_blocking` for the CPU-bound part) without the
    /// caller awaiting its completion — the seam `RunBacktestUseCase`/
    /// `RunOptimizationUseCase` use to return a job id immediately while
    /// the work continues, updating a repository as it progresses.
    /// `infrastructure::execution::TokioTaskExecutor` implements this as
    /// a plain `tokio::spawn`.
    fn spawn_background<F>(&self, f: F)
    where
        F: std::future::Future<Output = ()> + Send + 'static;
}
