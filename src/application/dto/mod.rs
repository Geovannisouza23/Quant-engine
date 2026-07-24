//! Transport-agnostic data shapes sitting between `interfaces::grpc`
//! (protobuf) and `domain` — the layer that owns `serde` where domain
//! deliberately avoids it. Money/decimal fields stay string-typed here,
//! matching the proto's own "decimal-as-string, never a float"
//! convention; `application::mapper` is the only place a DTO string is
//! parsed into a `rust_decimal::Decimal` or built back from one.

pub mod backtest;
pub mod dataset;
pub mod decision;
pub mod feature;
pub mod market;
pub mod optimization;
pub mod prediction;
pub mod signal;
pub mod strategy;

pub use backtest::*;
pub use dataset::*;
pub use decision::*;
pub use feature::*;
pub use market::*;
pub use optimization::*;
pub use prediction::*;
pub use signal::*;
pub use strategy::*;
