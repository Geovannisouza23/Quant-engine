//! Dedicated worker process for optimization jobs. See the doc comment
//! on `quant_engine::app::run_worker` for what this binary currently
//! does (and does not yet do) versus `quant-realtime`.

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    quant_engine::app::run_worker().await
}
