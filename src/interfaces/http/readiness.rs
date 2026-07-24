use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Serialize;

use super::HttpState;

#[derive(Debug, Serialize)]
pub struct ReadinessBody {
    pub ready: bool,
    pub strategy_registry_loaded: bool,
    pub resource_scheduler_saturated: bool,
}

/// Readiness: "can this instance usefully serve traffic right now".
/// Reflects `application::query::HealthQuery` — the strategy registry
/// being loaded and the `ResourceScheduler` not being saturated. Does
/// *not* probe NATS/Postgres/the model provider directly (those failures
/// surface per-RPC instead of taking the whole instance out of rotation
/// for a dependency only some RPCs need).
pub async fn readiness(State(state): State<HttpState>) -> (StatusCode, Json<ReadinessBody>) {
    let report = state.health_query.execute();
    let status = if report.ready {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (
        status,
        Json(ReadinessBody {
            ready: report.ready,
            strategy_registry_loaded: report.strategy_registry_loaded,
            resource_scheduler_saturated: report.resource_scheduler_saturated,
        }),
    )
}
