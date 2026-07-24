use std::sync::Arc;

use crate::application::dto::{
    BacktestConfigDto, BacktestMetricsDto, EquityPointDto, TradeRecordDto,
};
use crate::domain::backtest::{
    BacktestConfiguration, BacktestMetrics, ClosePriceExecution, ConservativeExecution,
    ExecutionModel, ExitReason, FeeRate, InitialCapital, MetricValue, NextOpenExecution,
    OhlcExecution, Slippage, Trade,
};
use crate::domain::market::{Symbol, Timeframe};
use crate::domain::shared::{Percentage, Price, Timestamp, parse_decimal_str};

use super::MappingError;

pub fn backtest_configuration_from_dto(
    dto: &BacktestConfigDto,
) -> Result<BacktestConfiguration, MappingError> {
    Ok(BacktestConfiguration {
        symbol: Symbol::new(&dto.symbol)?,
        timeframe: Timeframe::parse(&dto.timeframe)?,
        initial_capital: InitialCapital::new(Price::parse(&dto.initial_capital)?),
        fee_rate: FeeRate::new(Percentage::new(parse_decimal_str(&dto.fee_rate)?))?,
        slippage: Slippage::new(Percentage::new(parse_decimal_str(&dto.slippage)?))?,
        allow_short: dto.allow_short,
        risk_per_trade: Percentage::new(rust_decimal_macros::dec!(0.02)),
    })
}

pub fn execution_model_from_str(value: &str) -> Result<Arc<dyn ExecutionModel>, MappingError> {
    let model: Arc<dyn ExecutionModel> = match value {
        "CLOSE_PRICE" | "close_price" => Arc::new(ClosePriceExecution),
        "NEXT_OPEN" | "next_open" => Arc::new(NextOpenExecution),
        "OHLC" | "ohlc" => Arc::new(OhlcExecution),
        "CONSERVATIVE" | "conservative" | "" => Arc::new(ConservativeExecution),
        other => {
            return Err(MappingError::InvalidEnumValue {
                field: "execution_model",
                value: other.to_string(),
            });
        }
    };
    Ok(model)
}

fn metric_to_dto_string(value: MetricValue) -> Option<String> {
    value.value().map(|v| v.normalize().to_string())
}

pub fn backtest_metrics_to_dto(metrics: &BacktestMetrics) -> BacktestMetricsDto {
    BacktestMetricsDto {
        total_return: metric_to_dto_string(metrics.total_return),
        net_profit: metrics.net_profit.normalize().to_string(),
        gross_profit: metrics.gross_profit.normalize().to_string(),
        gross_loss: metrics.gross_loss.normalize().to_string(),
        win_rate: metric_to_dto_string(metrics.win_rate),
        loss_rate: metric_to_dto_string(metrics.loss_rate),
        total_trades: metrics.total_trades as u32,
        winning_trades: metrics.winning_trades as u32,
        losing_trades: metrics.losing_trades as u32,
        break_even_trades: metrics.break_even_trades as u32,
        average_trade: metric_to_dto_string(metrics.average_trade),
        average_winner: metric_to_dto_string(metrics.average_winner),
        average_loser: metric_to_dto_string(metrics.average_loser),
        largest_winner: metrics.largest_winner.normalize().to_string(),
        largest_loser: metrics.largest_loser.normalize().to_string(),
        profit_factor: metric_to_dto_string(metrics.profit_factor),
        payoff_ratio: metric_to_dto_string(metrics.payoff_ratio),
        expectancy: metric_to_dto_string(metrics.expectancy),
        max_drawdown: metrics.max_drawdown.normalize().to_string(),
        average_drawdown: metrics.average_drawdown.normalize().to_string(),
        recovery_factor: metric_to_dto_string(metrics.recovery_factor),
        sharpe_ratio: metric_to_dto_string(metrics.sharpe_ratio),
        sortino_ratio: metric_to_dto_string(metrics.sortino_ratio),
        calmar_ratio: metric_to_dto_string(metrics.calmar_ratio),
        volatility: metric_to_dto_string(metrics.volatility),
        exposure_time_pct: metric_to_dto_string(metrics.exposure_time_pct),
        average_holding_period_secs: metric_to_dto_string(metrics.average_holding_period_secs),
        max_consecutive_wins: metrics.max_consecutive_wins as u32,
        max_consecutive_losses: metrics.max_consecutive_losses as u32,
        total_fees: metrics.total_fees.normalize().to_string(),
        total_slippage: metrics.total_slippage.normalize().to_string(),
        final_equity: metrics.final_equity.normalize().to_string(),
    }
}

fn exit_reason_to_str(reason: ExitReason) -> &'static str {
    match reason {
        ExitReason::Stop => "STOP",
        ExitReason::Target => "TARGET",
        ExitReason::EndOfData => "END_OF_DATA",
    }
}

pub fn trade_to_dto(trade: &Trade) -> TradeRecordDto {
    TradeRecordDto {
        side: match trade.side {
            crate::domain::signal::ActionableSide::Buy => "BUY".to_string(),
            crate::domain::signal::ActionableSide::Sell => "SELL".to_string(),
        },
        entry_price: trade.entry_price.to_string(),
        exit_price: trade.exit_price.to_string(),
        quantity: trade.quantity.to_string(),
        entered_at: trade.entered_at.value(),
        exited_at: trade.exited_at.value(),
        pnl: trade.pnl.normalize().to_string(),
        fees: trade.fees.normalize().to_string(),
        slippage: trade.slippage.normalize().to_string(),
        exit_reason: exit_reason_to_str(trade.exit_reason).to_string(),
        mfe: trade.mfe.normalize().to_string(),
        mae: trade.mae.normalize().to_string(),
    }
}

pub fn equity_point_to_dto(point: &(Timestamp, rust_decimal::Decimal)) -> EquityPointDto {
    EquityPointDto {
        at: point.0.value(),
        equity: point.1.normalize().to_string(),
    }
}
