use crate::domain::event::NewsContext;
use crate::domain::market::{Candle, FundingSnapshot, OpenInterestSnapshot, OrderBookSnapshot};
use crate::domain::strategy::StrategyResult;

/// Everything `domain::services::feature_calculator` may read. All
/// fields except `candles` are optional — not every caller (gRPC
/// request, backtest bar) has order book/funding/OI/news/strategy
/// context available. `candles` is expected to already be a bounded,
/// `CandleSeries::up_to`-style view — `FeatureContext` itself doesn't
/// enforce that (it's a plain data bundle), the caller does.
pub struct FeatureContext<'a> {
    pub candles: &'a [Candle],
    pub order_book: Option<&'a OrderBookSnapshot>,
    pub funding: Option<&'a FundingSnapshot>,
    pub open_interest: Option<&'a OpenInterestSnapshot>,
    pub previous_open_interest: Option<&'a OpenInterestSnapshot>,
    pub news: Option<&'a NewsContext>,
    pub strategy_evaluation: Option<(&'a str, &'a StrategyResult)>,
}
