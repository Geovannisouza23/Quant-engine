//! Pure quantitative domain: candles, indicators, features, strategies,
//! signals, predictions, decisions, datasets, backtest/optimization/
//! simulation engines, and their Value Objects.
//!
//! This module tree must never depend on Tokio, Tonic, Prost, NATS, Axum,
//! SQLx, OpenTelemetry, Arrow, Parquet, ONNX, or anything under
//! `crate::{application,interfaces,infrastructure,config}` — enforced by
//! `tests/architecture/layering_test.rs`. Domain types are never protobuf
//! types.

pub mod backtest;
pub mod dataset;
pub mod decision;
pub mod event;
pub mod feature;
pub mod indicator;
pub mod market;
pub mod optimizer;
pub mod prediction;
pub mod services;
pub mod shared;
pub mod signal;
pub mod simulation;
pub mod strategy;
