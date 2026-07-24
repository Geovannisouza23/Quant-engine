use std::sync::Arc;

use crate::application::ports::output::ResourceScheduler;
use crate::domain::strategy::StrategyRegistry;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadinessReport {
    pub strategy_registry_loaded: bool,
    pub resource_scheduler_saturated: bool,
    pub ready: bool,
}

/// Aggregates the parts of readiness `application` has visibility into
/// (strategy registry, resource scheduler saturation). NATS/Postgres/
/// model-provider connectivity checks are `infrastructure`-specific and
/// are composed alongside this report by `interfaces::http::readiness`,
/// not duplicated here.
pub struct HealthQuery {
    strategy_registry: Arc<StrategyRegistry>,
    resource_scheduler: Arc<dyn ResourceScheduler>,
    queue_depth_max: usize,
}

impl HealthQuery {
    pub fn new(
        strategy_registry: Arc<StrategyRegistry>,
        resource_scheduler: Arc<dyn ResourceScheduler>,
        queue_depth_max: usize,
    ) -> Self {
        Self {
            strategy_registry,
            resource_scheduler,
            queue_depth_max,
        }
    }

    pub fn execute(&self) -> ReadinessReport {
        let strategy_registry_loaded = !self.strategy_registry.metadata().is_empty();
        let snapshot = self.resource_scheduler.snapshot();
        let resource_scheduler_saturated = snapshot.task_queue_depth >= self.queue_depth_max;
        ReadinessReport {
            strategy_registry_loaded,
            resource_scheduler_saturated,
            ready: strategy_registry_loaded && !resource_scheduler_saturated,
        }
    }
}
