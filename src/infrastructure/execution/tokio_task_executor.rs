use async_trait::async_trait;

use crate::application::ports::output::{ExecutorError, TaskExecutor};

/// Wraps `tokio::task::spawn_blocking`/`tokio::spawn` — the only file in
/// the crate allowed to call either directly on behalf of
/// `application::usecase`; every use case goes through the
/// `TaskExecutor` port instead.
#[derive(Debug, Clone, Copy, Default)]
pub struct TokioTaskExecutor;

#[async_trait]
impl TaskExecutor for TokioTaskExecutor {
    async fn run_blocking<F, R>(&self, f: F) -> Result<R, ExecutorError>
    where
        F: FnOnce() -> R + Send + 'static,
        R: Send + 'static,
    {
        tokio::task::spawn_blocking(f).await.map_err(|err| {
            if err.is_panic() {
                ExecutorError::Panicked(err.to_string())
            } else {
                ExecutorError::Panicked("blocking task was cancelled".to_string())
            }
        })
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
    async fn run_blocking_returns_the_closures_value() {
        let executor = TokioTaskExecutor;
        let result = executor.run_blocking(|| 2 + 2).await.unwrap();
        assert_eq!(result, 4);
    }

    #[tokio::test]
    async fn run_blocking_reports_a_panic_as_an_error_not_a_crash() {
        let executor = TokioTaskExecutor;
        let result = executor.run_blocking(|| -> i32 { panic!("boom") }).await;
        assert!(result.is_err());
    }
}
