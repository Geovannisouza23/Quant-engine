use axum::http::StatusCode;

/// Liveness: "is the process up and able to respond at all". Never
/// checks dependencies — that's `/ready`'s job. A load balancer that
/// restarts the process on a failing `/health` should never do so
/// because Postgres/NATS is briefly unavailable.
pub async fn health() -> StatusCode {
    StatusCode::OK
}
