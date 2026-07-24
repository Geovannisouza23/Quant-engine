//! Wire contracts: the generated gRPC/protobuf code (`grpc::quant::v1`)
//! and the versioned event envelope/payloads (`events`) this service
//! publishes to NATS JetStream. Nothing in `domain` depends on this
//! module; `application::mapper` is the only bridge between the two.

pub mod events;
pub mod grpc;
