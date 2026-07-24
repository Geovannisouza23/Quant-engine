use std::sync::Arc;

use chrono::{DateTime, Utc};
use futures::future::BoxFuture;
use serde::Deserialize;

use crate::application::dto::RegisterDecisionOutcomeRequestDto;
use crate::application::ports::input::RegisterOutcomePort;
use crate::contracts::events::EventEnvelope;

pub const SUBJECT: &str = "quant.decision.outcome.received";
pub const DURABLE_NAME: &str = "quant-engine-decision-outcome-received";

/// Async alternative to the synchronous `RegisterDecisionOutcome` RPC,
/// for a producer that would rather fire-and-forget onto NATS than hold
/// a gRPC call open — same fields, same target use case
/// (`RegisterOutcomePort`), same idempotency guarantee (keyed on
/// `decision_id`, enforced inside the use case/its repository, not by
/// this consumer).
#[derive(Debug, Deserialize)]
struct DecisionOutcomeReceivedPayload {
    decision_id: String,
    order_created: bool,
    executed: bool,
    rejection_reason: Option<String>,
    entry_price: Option<String>,
    exit_price: Option<String>,
    quantity: Option<String>,
    fees: Option<String>,
    slippage: Option<String>,
    pnl: Option<String>,
    exit_reason: Option<String>,
    entry_at: Option<DateTime<Utc>>,
    exit_at: Option<DateTime<Utc>>,
}

pub fn handler(
    port: Arc<dyn RegisterOutcomePort>,
) -> impl Fn(EventEnvelope<serde_json::Value>) -> BoxFuture<'static, Result<(), String>>
+ Send
+ Sync
+ 'static {
    move |envelope| {
        let port = port.clone();
        Box::pin(async move {
            let payload: DecisionOutcomeReceivedPayload =
                serde_json::from_value(envelope.payload).map_err(|err| err.to_string())?;
            let request = RegisterDecisionOutcomeRequestDto {
                decision_id: payload.decision_id,
                order_created: payload.order_created,
                executed: payload.executed,
                rejection_reason: payload.rejection_reason,
                entry_price: payload.entry_price,
                exit_price: payload.exit_price,
                quantity: payload.quantity,
                fees: payload.fees,
                slippage: payload.slippage,
                pnl: payload.pnl,
                exit_reason: payload.exit_reason,
                entry_at: payload.entry_at,
                exit_at: payload.exit_at,
            };
            port.execute(request)
                .await
                .map(|_| ())
                .map_err(|err| err.to_string())
        })
    }
}
