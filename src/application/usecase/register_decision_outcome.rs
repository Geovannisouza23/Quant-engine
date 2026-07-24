use std::sync::Arc;

use async_trait::async_trait;

use crate::application::ApplicationError;
use crate::application::dto::{
    RegisterDecisionOutcomeRequestDto, RegisterDecisionOutcomeResponseDto,
};
use crate::application::mapper::decision_mapper::decision_outcome_from_dto;
use crate::application::ports::input::RegisterOutcomePort;
use crate::application::ports::output::{Clock, DecisionRepository, EventBus};
use crate::contracts::events::EventEnvelope;
use crate::contracts::events::v1::DecisionOutcomeRegistered;

pub struct RegisterDecisionOutcomeUseCase {
    decisions: Arc<dyn DecisionRepository>,
    event_bus: Arc<dyn EventBus>,
    clock: Arc<dyn Clock>,
}

impl RegisterDecisionOutcomeUseCase {
    pub fn new(
        decisions: Arc<dyn DecisionRepository>,
        event_bus: Arc<dyn EventBus>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            decisions,
            event_bus,
            clock,
        }
    }
}

#[async_trait]
impl RegisterOutcomePort for RegisterDecisionOutcomeUseCase {
    async fn execute(
        &self,
        request: RegisterDecisionOutcomeRequestDto,
    ) -> Result<RegisterDecisionOutcomeResponseDto, ApplicationError> {
        let decision_id = request
            .decision_id
            .parse()
            .map_err(|_| ApplicationError::Validation("invalid decision_id".to_string()))?;
        let outcome = decision_outcome_from_dto(&request)?;

        // `apply_outcome` is idempotent on `decision_id` — a redelivered
        // or duplicate `RegisterDecisionOutcome` call is accepted, not an
        // error, matching the spec's "same id, same effect" idempotency
        // rule for this RPC.
        let applied = self.decisions.apply_outcome(decision_id, outcome).await?;
        let record = self
            .decisions
            .find_by_decision_id(decision_id)
            .await?
            .ok_or_else(|| ApplicationError::NotFound(format!("decision {decision_id}")))?;

        if applied {
            let now = self.clock.now();
            let event = EventEnvelope::new(
                "DecisionOutcomeRegistered",
                1,
                decision_id.to_string(),
                "decision",
                2,
                format!("{decision_id}-outcome-registered-2"),
                now.value(),
                serde_json::to_value(DecisionOutcomeRegistered {
                    decision_id: decision_id.to_string(),
                    training_record_id: record.record_id.to_string(),
                    order_created: request.order_created,
                })
                .unwrap_or(serde_json::Value::Null),
            );
            let _ = self.event_bus.publish(event).await;
        }

        Ok(RegisterDecisionOutcomeResponseDto {
            accepted: true,
            training_record_id: record.record_id.to_string(),
        })
    }
}
