//! Serves the full `QuantEngineService` gRPC surface plus HTTP
//! health/readiness/metrics. See `quant_engine::app::run_realtime` for
//! what actually gets wired up.

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    quant_engine::app::run_realtime().await
}
