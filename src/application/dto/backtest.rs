use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::market::CandleDto;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestConfigDto {
    pub symbol: String,
    pub timeframe: String,
    pub strategy_name: String,
    pub strategy_version: String,
    pub strategy_params: HashMap<String, String>,
    pub initial_capital: String,
    pub fee_rate: String,
    pub slippage: String,
    pub execution_model: String,
    pub start_at: Option<DateTime<Utc>>,
    pub end_at: Option<DateTime<Utc>>,
    pub allow_short: bool,
    pub model_name: Option<String>,
    pub model_version: Option<String>,
    pub generate_training_records: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunBacktestRequestDto {
    pub request_id: String,
    pub config: BacktestConfigDto,
    pub candles: Vec<CandleDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunBacktestResponseDto {
    pub backtest_id: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestMetricsDto {
    pub total_return: Option<String>,
    pub net_profit: String,
    pub gross_profit: String,
    pub gross_loss: String,
    pub win_rate: Option<String>,
    pub loss_rate: Option<String>,
    pub total_trades: u32,
    pub winning_trades: u32,
    pub losing_trades: u32,
    pub break_even_trades: u32,
    pub average_trade: Option<String>,
    pub average_winner: Option<String>,
    pub average_loser: Option<String>,
    pub largest_winner: String,
    pub largest_loser: String,
    pub profit_factor: Option<String>,
    pub payoff_ratio: Option<String>,
    pub expectancy: Option<String>,
    pub max_drawdown: String,
    pub average_drawdown: String,
    pub recovery_factor: Option<String>,
    pub sharpe_ratio: Option<String>,
    pub sortino_ratio: Option<String>,
    pub calmar_ratio: Option<String>,
    pub volatility: Option<String>,
    pub exposure_time_pct: Option<String>,
    pub average_holding_period_secs: Option<String>,
    pub max_consecutive_wins: u32,
    pub max_consecutive_losses: u32,
    pub total_fees: String,
    pub total_slippage: String,
    pub final_equity: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradeRecordDto {
    pub side: String,
    pub entry_price: String,
    pub exit_price: String,
    pub quantity: String,
    pub entered_at: DateTime<Utc>,
    pub exited_at: DateTime<Utc>,
    pub pnl: String,
    pub fees: String,
    pub slippage: String,
    pub exit_reason: String,
    pub mfe: String,
    pub mae: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EquityPointDto {
    pub at: DateTime<Utc>,
    pub equity: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetBacktestResultRequestDto {
    pub backtest_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetBacktestResultResponseDto {
    pub backtest_id: String,
    pub status: String,
    pub metrics: Option<BacktestMetricsDto>,
    pub trades: Vec<TradeRecordDto>,
    pub equity_curve: Vec<EquityPointDto>,
    pub error_message: Option<String>,
    pub completed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestProgressDto {
    pub backtest_id: String,
    pub status: String,
    pub percent_complete: String,
    pub candles_processed: u64,
    pub total_candles: u64,
    pub trades_so_far: u64,
    pub updated_at: DateTime<Utc>,
}
