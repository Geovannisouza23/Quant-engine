use std::net::SocketAddr;

use axum::Router;
use axum::routing::get;

use super::{HttpState, health, metrics, readiness};

pub async fn serve(addr: SocketAddr, state: HttpState) -> std::io::Result<()> {
    let app = Router::new()
        .route("/health", get(health::health))
        .route("/ready", get(readiness::readiness))
        .route("/metrics", get(metrics::metrics))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!(%addr, "HTTP server listening");
    axum::serve(listener, app).await
}
