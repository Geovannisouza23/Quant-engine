//! Inbound adapters: gRPC (the primary transport — every RPC in
//! `contracts::grpc::quant::v1::QuantEngineService`), HTTP
//! (health/readiness/metrics), and NATS consumers for the handful of
//! externally-published events this service reacts to. Everything here
//! depends on `application` (ports + DTOs) only — never on a concrete
//! `infrastructure` adapter directly (those are wired in by `src/app`).

pub mod consumer;
pub mod grpc;
pub mod http;
