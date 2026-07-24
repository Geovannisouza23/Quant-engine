//! Unified CLI entry point. `src/bin/quant-{realtime,backtest-worker,
//! feature-worker,optimizer-worker}.rs` are thin wrappers around the same
//! `quant_engine::app` functions this dispatches to — both exist so
//! Docker `CMD` can target either a single multi-purpose binary or one
//! dedicated per role.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "quant-engine", version, about = "Aegis Quant Engine")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Serves gRPC + HTTP + NATS consumers (equivalent to `quant-realtime`).
    Realtime,
    /// Serves HTTP + NATS consumers only (equivalent to any `quant-*-worker`).
    BacktestWorker,
    FeatureWorker,
    OptimizerWorker,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Realtime => quant_engine::app::run_realtime().await,
        Command::BacktestWorker | Command::FeatureWorker | Command::OptimizerWorker => {
            quant_engine::app::run_worker().await
        }
    }
}
