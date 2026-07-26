//! Concrete adapters implementing `application::ports::output` — NATS,
//! Postgres, ONNX, Parquet, the local filesystem, observability, clocks,
//! ID generation. Nothing outside this module (and `src/app`, which
//! wires it up) references a type from here directly.

pub mod cache;
pub mod clock;
pub mod dataset;
pub mod execution;
pub mod identifier;
pub mod messaging;
pub mod model;
pub mod observability;
pub mod repository;
pub mod storage;
