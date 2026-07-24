use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration as StdDuration;

use async_trait::async_trait;

use crate::application::ApplicationError;
use crate::application::dto::{RunBacktestRequestDto, RunBacktestResponseDto};
use crate::application::mapper::backtest_mapper::{
    backtest_configuration_from_dto, execution_model_from_str,
};
use crate::application::mapper::market_mapper::candle_from_dto;
use crate::application::ports::input::RunBacktestPort;
use crate::application::ports::output::{
    BacktestRecord, BacktestRepository, Clock, EventBus, IdentifierGenerator, JobKind, JobStatus,
    ResourceScheduler, TaskExecutor,
};
use crate::contracts::events::EventEnvelope;
use crate::contracts::events::v1::{
    BacktestCompleted, BacktestFailed, BacktestRequested, BacktestStarted,
};
use crate::domain::backtest::{BacktestEngine, NeverCancelled, ProgressReporter};
use crate::domain::market::{Candle, CandleSeries};
use crate::domain::services::RegimeDetector;
use crate::domain::shared::{BacktestId, Id};
use crate::domain::strategy::{StrategyParams, StrategyRegistry};

pub struct RunBacktestUseCase<E: TaskExecutor> {
    strategy_registry: Arc<StrategyRegistry>,
    regime_detector: Arc<dyn RegimeDetector>,
    resource_scheduler: Arc<dyn ResourceScheduler>,
    backtest_repository: Arc<dyn BacktestRepository>,
    event_bus: Arc<dyn EventBus>,
    clock: Arc<dyn Clock>,
    identifiers: Arc<dyn IdentifierGenerator>,
    task_executor: Arc<E>,
    max_candles: usize,
}

impl<E: TaskExecutor> RunBacktestUseCase<E> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        strategy_registry: Arc<StrategyRegistry>,
        regime_detector: Arc<dyn RegimeDetector>,
        resource_scheduler: Arc<dyn ResourceScheduler>,
        backtest_repository: Arc<dyn BacktestRepository>,
        event_bus: Arc<dyn EventBus>,
        clock: Arc<dyn Clock>,
        identifiers: Arc<dyn IdentifierGenerator>,
        task_executor: Arc<E>,
        max_candles: usize,
    ) -> Self {
        Self {
            strategy_registry,
            regime_detector,
            resource_scheduler,
            backtest_repository,
            event_bus,
            clock,
            identifiers,
            task_executor,
            max_candles,
        }
    }
}

/// Bridges `domain::backtest::ProgressReporter` (a synchronous callback,
/// called from inside `TaskExecutor::run_blocking`'s closure) to a pair
/// of lock-free atomics a separate async task polls — this is what lets
/// progress updates reach `BacktestRepository` without the blocking
/// closure itself needing any async/runtime access.
struct AtomicProgress {
    processed: Arc<AtomicU64>,
    trades: Arc<AtomicU64>,
}
impl ProgressReporter for AtomicProgress {
    fn report(&mut self, processed: usize, _total: usize, trades_so_far: usize) {
        self.processed.store(processed as u64, Ordering::Relaxed);
        self.trades.store(trades_so_far as u64, Ordering::Relaxed);
    }
}

#[async_trait]
impl<E: TaskExecutor> RunBacktestPort for RunBacktestUseCase<E> {
    async fn execute(
        &self,
        request: RunBacktestRequestDto,
    ) -> Result<RunBacktestResponseDto, ApplicationError> {
        if request.candles.len() > self.max_candles {
            return Err(ApplicationError::Validation(format!(
                "request has {} candles, exceeding the configured limit of {}",
                request.candles.len(),
                self.max_candles
            )));
        }
        let config = backtest_configuration_from_dto(&request.config)?;
        let execution_model = execution_model_from_str(&request.config.execution_model)?;
        let strategy = self
            .strategy_registry
            .require(&request.config.strategy_name)
            .map_err(|e| ApplicationError::Validation(e.to_string()))?;
        let candles: Vec<Candle> = request
            .candles
            .iter()
            .map(candle_from_dto)
            .collect::<Result<_, _>>()?;
        let series = CandleSeries::new(candles)?;
        let total_candles = series.len() as u64;

        let backtest_id: BacktestId = Id::new(self.identifiers.new_id())?;
        let now = self.clock.now();
        let initial_record = BacktestRecord {
            backtest_id,
            status: JobStatus::Queued,
            result: None,
            error_message: None,
            candles_processed: 0,
            total_candles,
            trades_so_far: 0,
            created_at: now,
            completed_at: None,
        };
        self.backtest_repository.save(&initial_record).await?;

        let requested_event = EventEnvelope::new(
            "BacktestRequested",
            1,
            backtest_id.to_string(),
            "backtest",
            1,
            format!("{backtest_id}-requested-1"),
            now.value(),
            serde_json::to_value(BacktestRequested {
                backtest_id: backtest_id.to_string(),
                symbol: request.config.symbol.clone(),
                strategy_name: request.config.strategy_name.clone(),
            })
            .unwrap_or(serde_json::Value::Null),
        );
        let _ = self.event_bus.publish(requested_event).await;

        let permit = self.resource_scheduler.acquire(JobKind::Backtest).await?;

        let processed_counter = Arc::new(AtomicU64::new(0));
        let trades_counter = Arc::new(AtomicU64::new(0));
        let done = Arc::new(AtomicBool::new(false));

        // Progress poller: cheap, bounded-lifetime background task that
        // mirrors the atomics into the repository until the main run
        // finishes.
        {
            let repo = self.backtest_repository.clone();
            let processed_counter = processed_counter.clone();
            let trades_counter = trades_counter.clone();
            let done = done.clone();
            self.task_executor.spawn_background(async move {
                // arch-allow(tokio): a timer tick inside a future already
                // dispatched through `TaskExecutor::spawn_background` — not
                // a new runtime-dispatch decision, so this doesn't warrant
                // widening the `TaskExecutor` port for one call site.
                let mut ticker = tokio::time::interval(StdDuration::from_millis(500));
                loop {
                    ticker.tick().await;
                    let processed = processed_counter.load(Ordering::Relaxed);
                    let trades = trades_counter.load(Ordering::Relaxed);
                    let _ = repo.update_progress(backtest_id, processed, trades).await;
                    if done.load(Ordering::Relaxed) {
                        break;
                    }
                }
            });
        }

        let repo = self.backtest_repository.clone();
        let event_bus = self.event_bus.clone();
        let clock = self.clock.clone();
        let regime_detector = self.regime_detector.clone();
        let task_executor = self.task_executor.clone();

        self.task_executor.spawn_background(async move {
            let _permit = permit; // released when this task ends
            let mut running = initial_record.clone();
            running.status = JobStatus::Running;
            let _ = repo.save(&running).await;
            let started = EventEnvelope::new(
                "BacktestStarted",
                1,
                backtest_id.to_string(),
                "backtest",
                2,
                format!("{backtest_id}-started-2"),
                clock.now().value(),
                serde_json::to_value(BacktestStarted {
                    backtest_id: backtest_id.to_string(),
                    total_candles,
                })
                .unwrap_or(serde_json::Value::Null),
            );
            let _ = event_bus.publish(started).await;

            let mut reporter = AtomicProgress {
                processed: processed_counter.clone(),
                trades: trades_counter.clone(),
            };
            let outcome = task_executor
                .run_blocking(move || {
                    let engine = BacktestEngine::new(
                        strategy.as_ref(),
                        execution_model.as_ref(),
                        regime_detector.as_ref(),
                        &config,
                        StrategyParams::default(),
                    );
                    engine.run(&series, &NeverCancelled, &mut reporter)
                })
                .await;
            done.store(true, Ordering::Relaxed);

            let completed_at = clock.now();
            let mut final_record = running.clone();
            final_record.completed_at = Some(completed_at);
            match outcome {
                Ok(Ok(result)) => {
                    final_record.status = JobStatus::Completed;
                    final_record.candles_processed = result.candles_processed as u64;
                    final_record.trades_so_far = result.trades.len() as u64;
                    let net_profit = result.metrics.net_profit.normalize().to_string();
                    let total_trades = result.trades.len() as u32;
                    final_record.result = Some(result);
                    let _ = repo.save(&final_record).await;
                    let event = EventEnvelope::new(
                        "BacktestCompleted",
                        1,
                        backtest_id.to_string(),
                        "backtest",
                        3,
                        format!("{backtest_id}-completed-3"),
                        completed_at.value(),
                        serde_json::to_value(BacktestCompleted {
                            backtest_id: backtest_id.to_string(),
                            total_trades,
                            net_profit,
                        })
                        .unwrap_or(serde_json::Value::Null),
                    );
                    let _ = event_bus.publish(event).await;
                }
                Ok(Err(domain_err)) => {
                    final_record.status = JobStatus::Failed;
                    final_record.error_message = Some(domain_err.to_string());
                    let _ = repo.save(&final_record).await;
                    let event = EventEnvelope::new(
                        "BacktestFailed",
                        1,
                        backtest_id.to_string(),
                        "backtest",
                        3,
                        format!("{backtest_id}-failed-3"),
                        completed_at.value(),
                        serde_json::to_value(BacktestFailed {
                            backtest_id: backtest_id.to_string(),
                            reason: domain_err.to_string(),
                        })
                        .unwrap_or(serde_json::Value::Null),
                    );
                    let _ = event_bus.publish(event).await;
                }
                Err(exec_err) => {
                    final_record.status = JobStatus::Failed;
                    final_record.error_message = Some(exec_err.to_string());
                    let _ = repo.save(&final_record).await;
                }
            }
        });

        Ok(RunBacktestResponseDto {
            backtest_id: backtest_id.to_string(),
            status: "QUEUED".to_string(),
        })
    }
}
