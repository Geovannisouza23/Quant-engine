//! OTLP (gRPC) span exporter and tracer provider. Building this is
//! optional and side-effect-free when disabled: an empty
//! `ObservabilityConfig::otlp_endpoint` means "no collector configured",
//! and `init` returns `Ok(None)` rather than trying (and failing) to
//! reach `localhost:4317` by default.

use opentelemetry_otlp::{SpanExporter, WithExportConfig};
use opentelemetry_sdk::trace::SdkTracerProvider;

use crate::config::ObservabilityConfig;

#[derive(Debug, thiserror::Error)]
#[error("failed to build the OTLP span exporter: {0}")]
pub struct TracingInitError(String);

/// Builds the OTLP tracer provider and installs it as the global
/// tracer provider. The caller (see [`super::logging::init`]) is
/// responsible for deriving a `tracing_opentelemetry` layer from the
/// returned provider and for calling `shutdown()` on it at process exit
/// so batched spans still in flight get flushed.
pub fn init(config: &ObservabilityConfig) -> Result<Option<SdkTracerProvider>, TracingInitError> {
    if config.otlp_endpoint.is_empty() {
        return Ok(None);
    }

    let exporter = SpanExporter::builder()
        .with_tonic()
        .with_endpoint(config.otlp_endpoint.clone())
        .build()
        .map_err(|err| TracingInitError(err.to_string()))?;

    let provider = SdkTracerProvider::builder()
        .with_batch_exporter(exporter)
        .with_resource(super::resource(config))
        .build();

    opentelemetry::global::set_tracer_provider(provider.clone());
    Ok(Some(provider))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn does_nothing_when_no_otlp_endpoint_is_configured() {
        let config = ObservabilityConfig {
            otlp_endpoint: String::new(),
            ..Default::default()
        };
        let provider = init(&config).unwrap();
        assert!(provider.is_none());
    }
}
