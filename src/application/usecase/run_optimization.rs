use std::sync::Arc;

use async_trait::async_trait;
use rust_decimal::Decimal;

use crate::application::ApplicationError;
use crate::application::dto::{RunOptimizationRequestDto, RunOptimizationResponseDto};
use crate::application::mapper::backtest_mapper::{
    backtest_configuration_from_dto, execution_model_from_str,
};
use crate::application::mapper::market_mapper::candle_from_dto;
use crate::application::ports::input::RunOptimizationPort;
use crate::application::ports::output::{
    Clock, EventBus, IdentifierGenerator, JobKind, JobStatus, OptimizationRecord,
    OptimizationRepository, ResourceScheduler, TaskExecutor,
};
use crate::contracts::events::EventEnvelope;
use crate::contracts::events::v1::{OptimizationCompleted, OptimizationRequested};
use crate::domain::backtest::{BacktestEngine, NeverCancelled, NoopProgress};
use crate::domain::market::{Candle, CandleSeries};
use crate::domain::optimizer::{
    GridSearch, MinDrawdownObjective, NetProfitObjective, Objective, OptimizationResult,
    ParameterRange, ParameterSet, ProfitFactorObjective, RandomSearch, RiskAdjustedReturnObjective,
    SearchSpace, SharpeObjective, SortinoObjective, StabilityObjective,
};
use crate::domain::services::RegimeDetector;
use crate::domain::shared::{Id, OptimizationId, parse_decimal_str};
use crate::domain::strategy::{StrategyParams, StrategyRegistry};

pub struct RunOptimizationUseCase<E: TaskExecutor> {
    strategy_registry: Arc<StrategyRegistry>,
    regime_detector: Arc<dyn RegimeDetector>,
    resource_scheduler: Arc<dyn ResourceScheduler>,
    optimization_repository: Arc<dyn OptimizationRepository>,
    event_bus: Arc<dyn EventBus>,
    clock: Arc<dyn Clock>,
    identifiers: Arc<dyn IdentifierGenerator>,
    task_executor: Arc<E>,
    max_candles: usize,
    min_trades_for_full_confidence: usize,
}

impl<E: TaskExecutor> RunOptimizationUseCase<E> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        strategy_registry: Arc<StrategyRegistry>,
        regime_detector: Arc<dyn RegimeDetector>,
        resource_scheduler: Arc<dyn ResourceScheduler>,
        optimization_repository: Arc<dyn OptimizationRepository>,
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
            optimization_repository,
            event_bus,
            clock,
            identifiers,
            task_executor,
            max_candles,
            min_trades_for_full_confidence: 5,
        }
    }

    fn build_objective(&self, name: &str) -> Arc<dyn Objective> {
        let min_trades = self.min_trades_for_full_confidence;
        match name {
            "PROFIT_FACTOR" => Arc::new(ProfitFactorObjective { min_trades }),
            "SHARPE" => Arc::new(SharpeObjective { min_trades }),
            "SORTINO" => Arc::new(SortinoObjective { min_trades }),
            "MIN_DRAWDOWN" => Arc::new(MinDrawdownObjective { min_trades }),
            "RISK_ADJUSTED_RETURN" => Arc::new(RiskAdjustedReturnObjective { min_trades }),
            "STABILITY" => Arc::new(StabilityObjective { min_trades }),
            _ => Arc::new(NetProfitObjective { min_trades }),
        }
    }
}

fn search_space_from_dto(
    entries: &[crate::application::dto::ParameterRangeDto],
) -> Result<SearchSpace, ApplicationError> {
    let mut parameters = Vec::with_capacity(entries.len());
    for entry in entries {
        let range = if !entry.choices.is_empty() {
            let choices = entry
                .choices
                .iter()
                .map(|c| parse_decimal_str(c))
                .collect::<Result<Vec<_>, _>>()?;
            ParameterRange::Discrete { choices }
        } else {
            let min = entry
                .min
                .as_deref()
                .map(parse_decimal_str)
                .transpose()?
                .ok_or_else(|| {
                    ApplicationError::Validation(format!(
                        "parameter '{}' has neither choices nor min/max",
                        entry.name
                    ))
                })?;
            let max = entry
                .max
                .as_deref()
                .map(parse_decimal_str)
                .transpose()?
                .unwrap_or(min);
            let step = entry
                .step
                .as_deref()
                .map(parse_decimal_str)
                .transpose()?
                .unwrap_or(Decimal::ONE);
            ParameterRange::Continuous { min, max, step }
        };
        parameters.push((entry.name.clone(), range));
    }
    Ok(SearchSpace::new(parameters)?)
}

#[async_trait]
impl<E: TaskExecutor> RunOptimizationPort for RunOptimizationUseCase<E> {
    async fn execute(
        &self,
        request: RunOptimizationRequestDto,
    ) -> Result<RunOptimizationResponseDto, ApplicationError> {
        if request.candles.len() > self.max_candles {
            return Err(ApplicationError::Validation(format!(
                "request has {} candles, exceeding the configured limit of {}",
                request.candles.len(),
                self.max_candles
            )));
        }
        let base_config = backtest_configuration_from_dto(&request.base_config)?;
        let execution_model = execution_model_from_str(&request.base_config.execution_model)?;
        let strategy = self
            .strategy_registry
            .require(&request.base_config.strategy_name)
            .map_err(|e| ApplicationError::Validation(e.to_string()))?;
        let candles: Vec<Candle> = request
            .candles
            .iter()
            .map(candle_from_dto)
            .collect::<Result<_, _>>()?;
        let series = CandleSeries::new(candles)?;

        let search_space = search_space_from_dto(&request.search_space)?;
        let candidates: Vec<ParameterSet> = if request.algorithm == "GRID" {
            GridSearch.generate(&search_space, request.max_iterations.max(1) as usize)
        } else {
            RandomSearch {
                seed: self.clock.now().value().timestamp() as u64,
            }
            .generate(&search_space, request.max_iterations.max(1) as usize)
        };
        let objective = self.build_objective(&request.objective);

        let optimization_id: OptimizationId = Id::new(self.identifiers.new_id())?;
        let now = self.clock.now();
        let initial_record = OptimizationRecord {
            optimization_id,
            status: JobStatus::Queued,
            result: None,
            error_message: None,
            iterations_evaluated: 0,
            total_iterations: candidates.len() as u32,
            created_at: now,
            completed_at: None,
        };
        self.optimization_repository.save(&initial_record).await?;

        let requested_event = EventEnvelope::new(
            "OptimizationRequested",
            1,
            optimization_id.to_string(),
            "optimization",
            1,
            format!("{optimization_id}-requested-1"),
            now.value(),
            serde_json::to_value(OptimizationRequested {
                optimization_id: optimization_id.to_string(),
                strategy_name: request.base_config.strategy_name.clone(),
                algorithm: request.algorithm.clone(),
            })
            .unwrap_or(serde_json::Value::Null),
        );
        let _ = self.event_bus.publish(requested_event).await;

        let permit = self
            .resource_scheduler
            .acquire(JobKind::Optimization)
            .await?;
        let repo = self.optimization_repository.clone();
        let event_bus = self.event_bus.clone();
        let clock = self.clock.clone();
        let regime_detector = self.regime_detector.clone();
        let task_executor = self.task_executor.clone();
        let objective_name: &'static str = match request.objective.as_str() {
            "PROFIT_FACTOR" => "profit_factor",
            "SHARPE" => "sharpe",
            "SORTINO" => "sortino",
            "MIN_DRAWDOWN" => "min_drawdown",
            "RISK_ADJUSTED_RETURN" => "risk_adjusted_return",
            "STABILITY" => "stability",
            _ => "net_profit",
        };

        self.task_executor.spawn_background(async move {
            let _permit = permit;
            let mut running = initial_record.clone();
            running.status = JobStatus::Running;
            let _ = repo.save(&running).await;

            let completion_clock = clock.clone();
            let outcome = task_executor
                .run_blocking(move || {
                    let mut evaluated: Vec<(ParameterSet, Decimal)> =
                        Vec::with_capacity(candidates.len());
                    for candidate in candidates {
                        let params_map: std::collections::HashMap<String, Decimal> =
                            candidate.entries().iter().cloned().collect();
                        let params = StrategyParams::new(params_map);
                        let engine = BacktestEngine::new(
                            strategy.as_ref(),
                            execution_model.as_ref(),
                            regime_detector.as_ref(),
                            &base_config,
                            params,
                        );
                        let score = match engine.run(&series, &NeverCancelled, &mut NoopProgress) {
                            Ok(result) => objective.score(&result),
                            Err(_) => Decimal::MIN,
                        };
                        evaluated.push((candidate, score));
                    }
                    OptimizationResult::from_evaluated(
                        evaluated,
                        objective_name,
                        completion_clock.now(),
                    )
                })
                .await;

            let completed_at = clock.now();
            let mut final_record = running.clone();
            final_record.completed_at = Some(completed_at);
            match outcome {
                Ok(Some(result)) => {
                    final_record.status = JobStatus::Completed;
                    final_record.iterations_evaluated = result.all_evaluated.len() as u32;
                    let best_score = result.score.normalize().to_string();
                    let iterations = result.all_evaluated.len() as u32;
                    final_record.result = Some(result);
                    let _ = repo.save(&final_record).await;
                    let event = EventEnvelope::new(
                        "OptimizationCompleted",
                        1,
                        optimization_id.to_string(),
                        "optimization",
                        3,
                        format!("{optimization_id}-completed-3"),
                        completed_at.value(),
                        serde_json::to_value(OptimizationCompleted {
                            optimization_id: optimization_id.to_string(),
                            best_score,
                            iterations_evaluated: iterations,
                        })
                        .unwrap_or(serde_json::Value::Null),
                    );
                    let _ = event_bus.publish(event).await;
                }
                Ok(None) => {
                    final_record.status = JobStatus::Failed;
                    final_record.error_message =
                        Some("search space produced no candidates".to_string());
                    let _ = repo.save(&final_record).await;
                }
                Err(exec_err) => {
                    final_record.status = JobStatus::Failed;
                    final_record.error_message = Some(exec_err.to_string());
                    let _ = repo.save(&final_record).await;
                }
            }
        });

        Ok(RunOptimizationResponseDto {
            optimization_id: optimization_id.to_string(),
            status: "QUEUED".to_string(),
        })
    }
}
