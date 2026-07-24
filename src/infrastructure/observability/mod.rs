//! Cross-cutting telemetry setup: structured logging, distributed
//! tracing (OTLP) and metrics (Prometheus). Everything here is invoked
//! exactly once, from `src/app`, before any other subsystem starts —
//! nothing in `domain`/`application` imports this module directly, they
//! only emit `tracing::*` events/spans and record OpenTelemetry
//! instruments obtained through the global providers installed here.

pub mod logging;
pub mod metrics;
pub mod tracing;

use opentelemetry::KeyValue;
use opentelemetry_sdk::Resource;

use crate::config::ObservabilityConfig;

fn resource(config: &ObservabilityConfig) -> Resource {
    Resource::builder()
        .with_service_name(config.service_name.clone())
        .with_attribute(KeyValue::new(
            "deployment.environment",
            config.environment.clone(),
        ))
        .build()
}
