use async_trait::async_trait;

use crate::application::ports::output::{ExecutorError, TaskExecutor};

/// A synchronous test double for `TaskExecutor`: `run_blocking` just
/// calls the closure inline (no thread pool, no cancellation), and
/// `spawn_background` still uses `tokio::spawn` since a fire-and-forget
/// future genuinely needs a runtime to drive it — only the CPU-bound
/// half of the port is faked here. Exists so unit/integration tests
/// don't need a full multi-threaded Tokio runtime just to exercise a
/// use case that happens to call `run_blocking`.
#[derive(Debug, Clone, Copy, Default)]
pub struct BlockingTaskExecutor;

#[async_trait]
impl TaskExecutor for BlockingTaskExecutor {
    async fn run_blocking<F, R>(&self, f: F) -> Result<R, ExecutorError>
    where
        F: FnOnce() -> R + Send + 'static,
        R: Send + 'static,
    {
        Ok(f())
    }

    fn spawn_background<F>(&self, f: F)
    where
        F: std::future::Future<Output = ()> + Send + 'static,
    {
        tokio::spawn(f);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn run_blocking_executes_inline() {
        let executor = BlockingTaskExecutor;
        assert_eq!(executor.run_blocking(|| 21 * 2).await.unwrap(), 42);
    }
}
