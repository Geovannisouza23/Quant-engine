use super::candle_series::{CandleSeries, MarketDataQualityReport};
use super::funding_snapshot::FundingSnapshot;
use super::market_regime::MarketRegime;
use super::open_interest_snapshot::OpenInterestSnapshot;
use super::order_book_snapshot::OrderBookSnapshot;

/// The single, read-only bundle passed into a strategy's evaluation
/// context — a validated candle series plus whatever optional market
/// context (order book, funding, open interest) and the currently
/// detected regime. Strategies and the backtest engine only ever see a
/// `MarketSnapshot` built from `CandleSeries::up_to`/`window`, never the
/// raw, unbounded series.
#[derive(Debug, Clone)]
pub struct MarketSnapshot<'a> {
    pub candles: &'a [super::candle::Candle],
    pub quality: MarketDataQualityReport,
    pub regime: MarketRegime,
    pub order_book: Option<&'a OrderBookSnapshot>,
    pub funding: Option<&'a FundingSnapshot>,
    pub open_interest: Option<&'a OpenInterestSnapshot>,
}

impl<'a> MarketSnapshot<'a> {
    pub fn from_series_up_to(
        series: &'a CandleSeries,
        index: usize,
        quality: MarketDataQualityReport,
        regime: MarketRegime,
    ) -> Self {
        Self {
            candles: series.up_to(index),
            quality,
            regime,
            order_book: None,
            funding: None,
            open_interest: None,
        }
    }

    pub fn with_order_book(mut self, order_book: &'a OrderBookSnapshot) -> Self {
        self.order_book = Some(order_book);
        self
    }

    pub fn with_funding(mut self, funding: &'a FundingSnapshot) -> Self {
        self.funding = Some(funding);
        self
    }

    pub fn with_open_interest(mut self, open_interest: &'a OpenInterestSnapshot) -> Self {
        self.open_interest = Some(open_interest);
        self
    }
}
