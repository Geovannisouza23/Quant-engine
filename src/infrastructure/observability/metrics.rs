//! Metrics pipeline: OpenTelemetry instruments (created anywhere in the
//! process via `opentelemetry::global::meter(...)`) are collected into a
//! `prometheus::Registry`, which is also what `MetricsHandle::render`
//! exposes as Prometheus text format for `interfaces::http::metrics`.
//! Unlike tracing, this is always active — Prometheus scraping is
//! pull-based, so there is no "no collector configured" case to skip.

use opentelemetry_sdk::metrics::SdkMeterProvider;
use prometheus::{Encoder, Registry, TextEncoder};

use crate::config::ObservabilityConfig;

#[derive(Debug, thiserror::Error)]
pub enum MetricsError {
    #[error("failed to build the Prometheus metrics exporter: {0}")]
    ExporterBuild(String),
    #[error("failed to encode metrics in Prometheus text format: {0}")]
    Encode(String),
}

#[derive(Clone)]
pub struct MetricsHandle {
    registry: Registry,
}

impl MetricsHandle {
    /// Renders the current state of every registered instrument as
    /// Prometheus exposition text — what the `/metrics` HTTP handler
    /// writes directly into the response body.
    pub fn render(&self) -> Result<String, MetricsError> {
        let metric_families = self.registry.gather();
        let mut buffer = Vec::new();
        TextEncoder::new()
            .encode(&metric_families, &mut buffer)
            .map_err(|err| MetricsError::Encode(err.to_string()))?;
        String::from_utf8(buffer).map_err(|err| MetricsError::Encode(err.to_string()))
    }
}

/// Builds the Prometheus-backed meter provider and installs it as the
/// global meter provider. Returns a [`MetricsHandle`] the composition
/// root hands to the HTTP server for `/metrics`.
pub fn init(config: &ObservabilityConfig) -> Result<MetricsHandle, MetricsError> {
    let registry = Registry::new();

    let exporter = opentelemetry_prometheus::exporter()
        .with_registry(registry.clone())
        .build()
        .map_err(|err| MetricsError::ExporterBuild(err.to_string()))?;

    let provider = SdkMeterProvider::builder()
        .with_reader(exporter)
        .with_resource(super::resource(config))
        .build();
    opentelemetry::global::set_meter_provider(provider);

    Ok(MetricsHandle { registry })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_prometheus_text_format_even_with_no_recorded_instruments() {
        let handle = init(&ObservabilityConfig::default()).unwrap();
        let rendered = handle.render().unwrap();
        // No instruments have recorded a value yet, but the exporter
        // still emits the OTel `target_info` gauge derived from the
        // resource — proves the registry/exporter/encoder wiring works
        // end to end without needing a real collector.
        assert!(
            rendered.contains("target_info"),
            "expected target_info in:\n{rendered}"
        );
    }
}
