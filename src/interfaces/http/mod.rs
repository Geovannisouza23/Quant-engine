//! Operational HTTP surface: liveness (`/health`), readiness (`/ready`),
//! and Prometheus scraping (`/metrics`). Deliberately separate from the
//! gRPC transport (`interfaces::grpc`) — orchestrators (Kubernetes,
//! Docker Compose healthchecks, Prometheus) speak plain HTTP, not gRPC.

pub mod health;
pub mod metrics;
pub mod readiness;
pub mod server;

use std::sync::Arc;

use crate::application::query::HealthQuery;
use crate::infrastructure::observability::metrics::MetricsHandle;

#[derive(Clone)]
pub struct HttpState {
    pub health_query: Arc<HealthQuery>,
    pub metrics_handle: Arc<MetricsHandle>,
}
