//! Assembles the tonic transport server: the `QuantEngineService` RPC
//! implementation plus standard gRPC health-checking and reflection
//! (`grpcurl -plaintext` works against a running instance without a
//! local copy of the `.proto`).

use std::net::SocketAddr;

use tonic::transport::Server;

use super::service::QuantEngineGrpcService;
use crate::contracts::grpc::quant::v1::quant_engine_service_server::QuantEngineServiceServer;

const FILE_DESCRIPTOR_SET: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/quant_v1_descriptor.bin"));

pub async fn serve(
    addr: SocketAddr,
    service: QuantEngineGrpcService,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let (health_reporter, health_service) = tonic_health::server::health_reporter();
    health_reporter
        .set_serving::<QuantEngineServiceServer<QuantEngineGrpcService>>()
        .await;

    let reflection_service = tonic_reflection::server::Builder::configure()
        .register_encoded_file_descriptor_set(FILE_DESCRIPTOR_SET)
        .build_v1()?;

    tracing::info!(%addr, "gRPC server listening");
    Server::builder()
        .add_service(health_service)
        .add_service(reflection_service)
        .add_service(QuantEngineServiceServer::new(service))
        .serve(addr)
        .await?;
    Ok(())
}
