//! Quant Engine — the quantitative processing service of the Aegis
//! trading system. Receives market data, validates it, computes
//! indicators/features, detects market regime, evaluates strategies,
//! consults *already-approved* models for inference, runs backtests /
//! optimizations / simulations, and publishes quantitative events.
//!
//! This crate NEVER sends orders, sizes positions, approves risk, holds
//! broker credentials, or promotes/trains a model. Only the Go Trading
//! Core executes orders, after its own Risk Manager approves. See
//! `docs/architecture.md` and `docs/decisions/`.
// Denied for production code, relaxed under `#[cfg(test)]` (unit tests
// compiled inline via `--all-targets`/`cargo test` share this crate's
// compilation unit, so a blanket `#![deny(...)]` would also reject the
// `.unwrap()` calls tests legitimately use to build fixtures). The
// authoritative check for this rule is `cargo clippy --lib --bins`
// (`make clippy`), which builds without `cfg(test)` active and therefore
// keeps the deny in force for every non-test line in the crate.
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

pub mod app;
pub mod application;
pub mod config;
pub mod contracts;
pub mod domain;
pub mod infrastructure;
pub mod interfaces;
