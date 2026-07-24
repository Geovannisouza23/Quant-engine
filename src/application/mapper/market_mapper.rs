use crate::application::dto::{
    CandleDto, DataQualityReportDto, FundingSnapshotDto, NewsContextDto, OpenInterestSnapshotDto,
    OrderBookLevelDto, OrderBookSnapshotDto,
};
use crate::domain::event::{NewsContext, NewsDirection, NewsSeverity};
use crate::domain::market::{
    Candle, FundingSnapshot, MarketDataQualityReport, OpenInterestSnapshot, OrderBookLevel,
    OrderBookSnapshot, QualityIssue, Symbol, Timeframe,
};
use crate::domain::shared::{Percentage, Price, Quantity, Timestamp, parse_decimal_str};
use crate::domain::signal::Confidence;

use super::MappingError;

pub fn candle_from_dto(dto: &CandleDto) -> Result<Candle, MappingError> {
    Ok(Candle::new(
        Symbol::new(&dto.symbol)?,
        Timeframe::parse(&dto.timeframe)?,
        Timestamp::new(dto.open_time),
        Timestamp::new(dto.close_time),
        Price::parse(&dto.open)?,
        Price::parse(&dto.high)?,
        Price::parse(&dto.low)?,
        Price::parse(&dto.close)?,
        Quantity::parse(&dto.volume)?,
        dto.closed,
    )?)
}

pub fn candle_to_dto(candle: &Candle) -> CandleDto {
    CandleDto {
        symbol: candle.symbol().to_string(),
        timeframe: candle.timeframe().to_string(),
        open_time: candle.open_time().value(),
        close_time: candle.close_time().value(),
        open: candle.open().to_string(),
        high: candle.high().to_string(),
        low: candle.low().to_string(),
        close: candle.close().to_string(),
        volume: candle.volume().to_string(),
        closed: candle.is_closed(),
    }
}

pub fn order_book_from_dto(
    symbol: &Symbol,
    dto: &OrderBookSnapshotDto,
) -> Result<OrderBookSnapshot, MappingError> {
    let level = |l: &OrderBookLevelDto| -> Result<OrderBookLevel, MappingError> {
        Ok(OrderBookLevel {
            price: Price::parse(&l.price)?,
            quantity: Quantity::parse(&l.quantity)?,
        })
    };
    let bids = dto.bids.iter().map(level).collect::<Result<Vec<_>, _>>()?;
    let asks = dto.asks.iter().map(level).collect::<Result<Vec<_>, _>>()?;
    Ok(OrderBookSnapshot::new(
        symbol.clone(),
        Timestamp::new(dto.timestamp),
        bids,
        asks,
    ))
}

pub fn funding_from_dto(
    symbol: &Symbol,
    dto: &FundingSnapshotDto,
) -> Result<FundingSnapshot, MappingError> {
    Ok(FundingSnapshot::new(
        symbol.clone(),
        parse_decimal_str(&dto.funding_rate)?,
        Timestamp::new(dto.next_funding_time),
        Timestamp::new(dto.observed_at),
    ))
}

pub fn open_interest_from_dto(
    symbol: &Symbol,
    dto: &OpenInterestSnapshotDto,
) -> Result<OpenInterestSnapshot, MappingError> {
    Ok(OpenInterestSnapshot::new(
        symbol.clone(),
        parse_decimal_str(&dto.open_interest)?,
        Timestamp::new(dto.observed_at),
    ))
}

pub fn news_context_from_dto(dto: &NewsContextDto) -> Result<NewsContext, MappingError> {
    let direction = match dto.direction.as_str() {
        "BULLISH" => NewsDirection::Bullish,
        "BEARISH" => NewsDirection::Bearish,
        "NEUTRAL" => NewsDirection::Neutral,
        other => {
            return Err(MappingError::InvalidEnumValue {
                field: "news_context.direction",
                value: other.to_string(),
            });
        }
    };
    let severity = match dto.severity.as_str() {
        "LOW" => NewsSeverity::Low,
        "MEDIUM" => NewsSeverity::Medium,
        "HIGH" => NewsSeverity::High,
        "CRITICAL" => NewsSeverity::Critical,
        other => {
            return Err(MappingError::InvalidEnumValue {
                field: "news_context.severity",
                value: other.to_string(),
            });
        }
    };
    let affected_assets = dto
        .affected_assets
        .iter()
        .map(Symbol::new)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(NewsContext::new(
        dto.event_type.clone(),
        direction,
        severity,
        Confidence::parse(&dto.confidence)?,
        affected_assets,
        dto.action.clone(),
        dto.source_count,
        dto.has_official_source,
    ))
}

pub fn quality_report_to_dto(report: &MarketDataQualityReport) -> DataQualityReportDto {
    DataQualityReportDto {
        total_candles: report.total_candles as u32,
        valid_candles: report.valid_candles as u32,
        duplicate_candles: report.duplicate_candles as u32,
        gap_count: report.gap_count as u32,
        out_of_order_candles: report.out_of_order_candles as u32,
        stale_candles: report.stale_candles as u32,
        incomplete_candles: report.incomplete_candles as u32,
        quality_score: report.quality_score.value().normalize().to_string(),
        warnings: report
            .warnings
            .iter()
            .map(quality_issue_to_string)
            .collect(),
    }
}

fn quality_issue_to_string(issue: &QualityIssue) -> String {
    match issue {
        QualityIssue::InsufficientCandles { minimum, found } => {
            format!("insufficient_candles: need {minimum}, found {found}")
        }
        QualityIssue::DuplicateTimestamp { at } => format!("duplicate_timestamp at {at}"),
        QualityIssue::OutOfOrder { at } => format!("out_of_order at {at}"),
        QualityIssue::GapDetected { after, .. } => format!("gap_detected after {after}"),
        QualityIssue::UnclosedCandle { at } => format!("unclosed_candle at {at}"),
        QualityIssue::SymbolMismatch { expected, found } => {
            format!("symbol_mismatch: expected {expected}, found {found}")
        }
        QualityIssue::TimeframeMismatch { expected, found } => {
            format!("timeframe_mismatch: expected {expected}, found {found}")
        }
        QualityIssue::StaleData { last_close, .. } => {
            format!("stale_data: last close at {last_close}")
        }
    }
}

/// Empty-input-safe default `Percentage` quality score, used where a
/// mapper needs a placeholder before real validation has run.
pub fn perfect_quality_placeholder(total_candles: usize) -> MarketDataQualityReport {
    MarketDataQualityReport {
        total_candles,
        valid_candles: total_candles,
        duplicate_candles: 0,
        gap_count: 0,
        out_of_order_candles: 0,
        stale_candles: 0,
        incomplete_candles: 0,
        quality_score: Percentage::new(rust_decimal::Decimal::ONE),
        warnings: Vec::new(),
    }
}
