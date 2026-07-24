use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::application::ports::output::{
    JobKind, ResourceExhaustedError, ResourcePermit, ResourceScheduler, ResourceSnapshot,
};

/// A single shared `tokio::Semaphore` backs `Backtest`/`FeatureBatch`/
/// `Optimization` admission when `heavy_job_mutual_exclusion` is `true`
/// (the default, matching the 4-vCPU deployment target): capping each
/// kind at one concurrent job *and* keeping the three kinds from running
/// simultaneously with each other collapse into the same constraint —
/// one semaphore of `permits` slots. Rejects fast (before even trying to
/// acquire) once `queue_depth_max` callers are already waiting, and
/// bounds how long any single caller waits via `admission_timeout`.
pub struct SemaphoreResourceScheduler {
    semaphore: Arc<Semaphore>,
    waiting: Arc<AtomicUsize>,
    active_backtests: Arc<AtomicUsize>,
    active_feature_jobs: Arc<AtomicUsize>,
    active_optimizations: Arc<AtomicUsize>,
    queue_depth_max: usize,
    admission_timeout: Duration,
}

impl SemaphoreResourceScheduler {
    pub fn new(permits: usize, queue_depth_max: usize, admission_timeout: Duration) -> Self {
        Self {
            semaphore: Arc::new(Semaphore::new(permits.max(1))),
            waiting: Arc::new(AtomicUsize::new(0)),
            active_backtests: Arc::new(AtomicUsize::new(0)),
            active_feature_jobs: Arc::new(AtomicUsize::new(0)),
            active_optimizations: Arc::new(AtomicUsize::new(0)),
            queue_depth_max,
            admission_timeout,
        }
    }

    fn counter_for(&self, kind: JobKind) -> &Arc<AtomicUsize> {
        match kind {
            JobKind::Backtest => &self.active_backtests,
            JobKind::FeatureBatch => &self.active_feature_jobs,
            JobKind::Optimization => &self.active_optimizations,
        }
    }
}

struct SemaphorePermit {
    _permit: OwnedSemaphorePermit,
    counter: Arc<AtomicUsize>,
}
impl ResourcePermit for SemaphorePermit {}
impl Drop for SemaphorePermit {
    fn drop(&mut self) {
        self.counter.fetch_sub(1, Ordering::SeqCst);
    }
}

#[async_trait]
impl ResourceScheduler for SemaphoreResourceScheduler {
    async fn acquire(
        &self,
        kind: JobKind,
    ) -> Result<Box<dyn ResourcePermit>, ResourceExhaustedError> {
        let depth = self.waiting.fetch_add(1, Ordering::SeqCst) + 1;
        if depth > self.queue_depth_max {
            self.waiting.fetch_sub(1, Ordering::SeqCst);
            return Err(ResourceExhaustedError::QueueFull {
                kind,
                depth,
                max: self.queue_depth_max,
            });
        }

        let acquired = tokio::time::timeout(
            self.admission_timeout,
            self.semaphore.clone().acquire_owned(),
        )
        .await;
        self.waiting.fetch_sub(1, Ordering::SeqCst);

        let permit = match acquired {
            Ok(Ok(permit)) => permit,
            // The semaphore is never `close()`-d in this adapter, so the
            // inner `AcquireError` case is unreachable in practice —
            // still handled explicitly rather than assumed away.
            Ok(Err(_)) => {
                return Err(ResourceExhaustedError::AdmissionTimeout {
                    kind,
                    waited_secs: self.admission_timeout.as_secs(),
                });
            }
            Err(_) => {
                return Err(ResourceExhaustedError::AdmissionTimeout {
                    kind,
                    waited_secs: self.admission_timeout.as_secs(),
                });
            }
        };

        let counter = self.counter_for(kind).clone();
        counter.fetch_add(1, Ordering::SeqCst);
        Ok(Box::new(SemaphorePermit {
            _permit: permit,
            counter,
        }))
    }

    fn snapshot(&self) -> ResourceSnapshot {
        ResourceSnapshot {
            active_backtests: self.active_backtests.load(Ordering::SeqCst),
            active_feature_jobs: self.active_feature_jobs.load(Ordering::SeqCst),
            active_optimizations: self.active_optimizations.load(Ordering::SeqCst),
            task_queue_depth: self.waiting.load(Ordering::SeqCst),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn second_heavy_job_waits_for_the_first_to_release() {
        let scheduler = SemaphoreResourceScheduler::new(1, 8, Duration::from_secs(5));
        let permit = scheduler.acquire(JobKind::Backtest).await.unwrap();
        assert_eq!(scheduler.snapshot().active_backtests, 1);

        drop(permit);
        assert_eq!(scheduler.snapshot().active_backtests, 0);

        let _second = scheduler.acquire(JobKind::Optimization).await.unwrap();
        assert_eq!(scheduler.snapshot().active_optimizations, 1);
    }

    #[tokio::test]
    async fn admission_times_out_when_saturated() {
        let scheduler = SemaphoreResourceScheduler::new(1, 8, Duration::from_millis(50));
        let _held = scheduler.acquire(JobKind::Backtest).await.unwrap();
        let result = scheduler.acquire(JobKind::FeatureBatch).await;
        assert!(matches!(
            result,
            Err(ResourceExhaustedError::AdmissionTimeout { .. })
        ));
    }
}
