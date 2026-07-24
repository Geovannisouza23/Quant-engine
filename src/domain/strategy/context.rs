use std::collections::HashMap;

use rust_decimal::Decimal;

use crate::domain::event::MarketEvent;
use crate::domain::market::MarketSnapshot;

/// Runtime-tunable strategy parameters coming off a request's `params`
/// map. A thin wrapper over `HashMap<String, Decimal>` rather than a bare
/// map so call sites go through a validated accessor instead of raw
/// indexing.
#[derive(Debug, Clone, Default)]
pub struct StrategyParams(HashMap<String, Decimal>);

impl StrategyParams {
    pub fn new(params: HashMap<String, Decimal>) -> Self {
        Self(params)
    }

    pub fn get(&self, key: &str) -> Option<Decimal> {
        self.0.get(key).copied()
    }

    pub fn get_or(&self, key: &str, default: Decimal) -> Decimal {
        self.0.get(key).copied().unwrap_or(default)
    }
}

/// Everything a `TradingStrategy::evaluate` call is allowed to see. Built
/// exclusively from `CandleSeries::up_to`/`window`
/// (`MarketSnapshot::from_series_up_to`), so a strategy structurally
/// cannot access candles beyond the point it is being evaluated at.
pub struct StrategyContext<'a> {
    pub snapshot: &'a MarketSnapshot<'a>,
    pub recent_events: &'a [MarketEvent],
    pub params: &'a StrategyParams,
}
