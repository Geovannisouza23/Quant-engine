//! Installs the single global `tracing` subscriber for the process:
//! an `EnvFilter` (driven by `ObservabilityConfig::log_level`), a
//! `fmt` layer (JSON or human-readable text, per `LogFormat`), and —
//! when an OTLP endpoint is configured — an `OpenTelemetryLayer` so
//! spans reach the collector alongside log lines reaching stdout.
//!
//! Call [`init`] exactly once, as early as possible in each binary's
//! `main`, before any `tracing::info!`/`error!`/`#[instrument]` fires.

use opentelemetry::trace::TracerProvider as _;
use opentelemetry_sdk::trace::SdkTracerProvider;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

use crate::config::{LogFormat, ObservabilityConfig};

#[derive(Debug, thiserror::Error)]
pub enum ObservabilityInitError {
    #[error(transparent)]
    Tracing(#[from] super::tracing::TracingInitError),
    #[error("failed to install the global tracing subscriber: {0}")]
    Subscriber(String),
}

/// Held by the composition root for the process lifetime. Dropping it
/// does *not* flush anything — call [`shutdown`](Self::shutdown)
/// explicitly during graceful shutdown so spans still sitting in the
/// OTLP batch processor are exported instead of lost.
pub struct ObservabilityGuard {
    tracer_provider: Option<SdkTracerProvider>,
}

impl ObservabilityGuard {
    pub fn shutdown(&self) {
        if let Some(provider) = &self.tracer_provider
            && let Err(err) = provider.shutdown()
        {
            eprintln!("failed to shut down the OTLP tracer provider cleanly: {err}");
        }
    }
}

pub fn init(config: &ObservabilityConfig) -> Result<ObservabilityGuard, ObservabilityInitError> {
    let env_filter =
        EnvFilter::try_new(&config.log_level).unwrap_or_else(|_| EnvFilter::new("info"));
    let tracer_provider = super::tracing::init(config)?;

    let otel_layer = tracer_provider.clone().map(|provider| {
        let tracer = provider.tracer(config.service_name.clone());
        tracing_opentelemetry::layer().with_tracer(tracer)
    });

    let registry = tracing_subscriber::registry()
        .with(env_filter)
        .with(otel_layer);

    let init_result = match config.log_format {
        LogFormat::Json => registry
            .with(tracing_subscriber::fmt::layer().json().with_target(true))
            .try_init(),
        LogFormat::Text => registry
            .with(tracing_subscriber::fmt::layer().with_target(true))
            .try_init(),
    };
    init_result.map_err(|err| ObservabilityInitError::Subscriber(err.to_string()))?;

    Ok(ObservabilityGuard { tracer_provider })
}
