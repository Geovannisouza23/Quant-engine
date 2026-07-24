use thiserror::Error;

use crate::domain::market::{MarketRegime, Symbol, Timeframe};
use crate::domain::shared::{DomainError, Price, SignalId, Timestamp};
use crate::domain::strategy::{StrategyName, StrategyVersion};

use super::confidence::Confidence;
use super::reason::Reason;
use super::signal_action::{ActionableSide, SignalAction};
use super::validity::valid_until;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum SignalError {
    #[error(transparent)]
    Domain(#[from] DomainError),
    #[error("a BUY/SELL signal requires at least one reason")]
    MissingReasons,
    #[error("stop price {stop} is on the wrong side of entry {entry} for a {side:?}")]
    InvalidStopSide {
        side: ActionableSide,
        entry: String,
        stop: String,
    },
    #[error("target price {target} is on the wrong side of entry {entry} for a {side:?}")]
    InvalidTargetSide {
        side: ActionableSide,
        entry: String,
        target: String,
    },
}

/// Newtypes over `Price` so a caller can't pass an entry where a stop is
/// expected, etc., even though all three share the same underlying type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntryPrice(Price);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StopPrice(Price);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TargetPrice(Price);

impl EntryPrice {
    pub fn new(price: Price) -> Self {
        Self(price)
    }
    pub fn value(&self) -> Price {
        self.0
    }
}
impl StopPrice {
    pub fn new(price: Price) -> Self {
        Self(price)
    }
    pub fn value(&self) -> Price {
        self.0
    }
}
impl TargetPrice {
    pub fn new(price: Price) -> Self {
        Self(price)
    }
    pub fn value(&self) -> Price {
        self.0
    }
}

/// Prices attached only to `Buy`/`Sell` signals — never present on
/// `Hold`. See [`TradeSignal::actionable`]/[`TradeSignal::hold`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PriceLevels {
    pub entry: EntryPrice,
    pub stop: StopPrice,
    pub target: TargetPrice,
}

/// The final, structurally-complete quantitative signal. Cannot be
/// constructed in an incomplete state: [`TradeSignal::actionable`] is the
/// only way to produce a `Buy`/`Sell` signal, and it requires entry,
/// stop, target, confidence, and at least one reason as arguments — there
/// is no setter-based builder that could be left half-filled.
/// [`TradeSignal::hold`] omits prices entirely, as the spec requires.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TradeSignal {
    id: SignalId,
    symbol: Symbol,
    timeframe: Timeframe,
    action: SignalAction,
    strategy: StrategyName,
    strategy_version: StrategyVersion,
    regime: MarketRegime,
    prices: Option<PriceLevels>,
    confidence: Confidence,
    reasons: Vec<Reason>,
    created_at: Timestamp,
    valid_until: Timestamp,
    engine_version: String,
}

impl TradeSignal {
    #[allow(clippy::too_many_arguments)]
    pub fn actionable(
        id: SignalId,
        symbol: Symbol,
        timeframe: Timeframe,
        side: ActionableSide,
        strategy: StrategyName,
        strategy_version: StrategyVersion,
        regime: MarketRegime,
        entry: EntryPrice,
        stop: StopPrice,
        target: TargetPrice,
        confidence: Confidence,
        reasons: Vec<Reason>,
        created_at: Timestamp,
        engine_version: String,
    ) -> Result<Self, SignalError> {
        if reasons.is_empty() {
            return Err(SignalError::MissingReasons);
        }
        match side {
            ActionableSide::Buy => {
                if stop.value().value() >= entry.value().value() {
                    return Err(SignalError::InvalidStopSide {
                        side,
                        entry: entry.value().to_string(),
                        stop: stop.value().to_string(),
                    });
                }
                if target.value().value() <= entry.value().value() {
                    return Err(SignalError::InvalidTargetSide {
                        side,
                        entry: entry.value().to_string(),
                        target: target.value().to_string(),
                    });
                }
            }
            ActionableSide::Sell => {
                if stop.value().value() <= entry.value().value() {
                    return Err(SignalError::InvalidStopSide {
                        side,
                        entry: entry.value().to_string(),
                        stop: stop.value().to_string(),
                    });
                }
                if target.value().value() >= entry.value().value() {
                    return Err(SignalError::InvalidTargetSide {
                        side,
                        entry: entry.value().to_string(),
                        target: target.value().to_string(),
                    });
                }
            }
        }
        let valid_until_ts = valid_until(created_at, timeframe);
        Ok(Self {
            id,
            symbol,
            timeframe,
            action: side.into(),
            strategy,
            strategy_version,
            regime,
            prices: Some(PriceLevels {
                entry,
                stop,
                target,
            }),
            confidence,
            reasons,
            created_at,
            valid_until: valid_until_ts,
            engine_version,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn hold(
        id: SignalId,
        symbol: Symbol,
        timeframe: Timeframe,
        strategy: StrategyName,
        strategy_version: StrategyVersion,
        regime: MarketRegime,
        confidence: Confidence,
        reasons: Vec<Reason>,
        created_at: Timestamp,
        engine_version: String,
    ) -> Result<Self, SignalError> {
        if reasons.is_empty() {
            return Err(SignalError::MissingReasons);
        }
        let valid_until_ts = valid_until(created_at, timeframe);
        Ok(Self {
            id,
            symbol,
            timeframe,
            action: SignalAction::Hold,
            strategy,
            strategy_version,
            regime,
            prices: None,
            confidence,
            reasons,
            created_at,
            valid_until: valid_until_ts,
            engine_version,
        })
    }

    pub fn id(&self) -> SignalId {
        self.id
    }
    pub fn symbol(&self) -> &Symbol {
        &self.symbol
    }
    pub fn timeframe(&self) -> Timeframe {
        self.timeframe
    }
    pub fn action(&self) -> SignalAction {
        self.action
    }
    pub fn strategy(&self) -> &StrategyName {
        &self.strategy
    }
    pub fn strategy_version(&self) -> &StrategyVersion {
        &self.strategy_version
    }
    pub fn regime(&self) -> MarketRegime {
        self.regime
    }
    pub fn prices(&self) -> Option<PriceLevels> {
        self.prices
    }
    pub fn confidence(&self) -> Confidence {
        self.confidence
    }
    pub fn reasons(&self) -> &[Reason] {
        &self.reasons
    }
    pub fn created_at(&self) -> Timestamp {
        self.created_at
    }
    pub fn valid_until(&self) -> Timestamp {
        self.valid_until
    }
    pub fn engine_version(&self) -> &str {
        &self.engine_version
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;

    use super::*;
    use crate::domain::shared::Id;

    fn ids() -> SignalId {
        Id::generate()
    }

    fn strategy() -> (StrategyName, StrategyVersion) {
        (
            StrategyName::new("momentum").unwrap(),
            StrategyVersion::new("1.0.0").unwrap(),
        )
    }

    #[test]
    fn buy_signal_requires_stop_below_entry() {
        let (name, version) = strategy();
        let result = TradeSignal::actionable(
            ids(),
            Symbol::new("BTCUSDT").unwrap(),
            Timeframe::M5,
            ActionableSide::Buy,
            name,
            version,
            MarketRegime::TrendingUp,
            EntryPrice::new(Price::new(dec!(100)).unwrap()),
            StopPrice::new(Price::new(dec!(105)).unwrap()), // wrong side
            TargetPrice::new(Price::new(dec!(110)).unwrap()),
            Confidence::new(dec!(0.7)).unwrap(),
            vec![Reason::new("momentum breakout")],
            Timestamp::now(),
            "0.1.0".to_string(),
        );
        assert!(matches!(result, Err(SignalError::InvalidStopSide { .. })));
    }

    #[test]
    fn well_formed_buy_signal_is_accepted() {
        let (name, version) = strategy();
        let result = TradeSignal::actionable(
            ids(),
            Symbol::new("BTCUSDT").unwrap(),
            Timeframe::M5,
            ActionableSide::Buy,
            name,
            version,
            MarketRegime::TrendingUp,
            EntryPrice::new(Price::new(dec!(100)).unwrap()),
            StopPrice::new(Price::new(dec!(95)).unwrap()),
            TargetPrice::new(Price::new(dec!(110)).unwrap()),
            Confidence::new(dec!(0.7)).unwrap(),
            vec![Reason::new("momentum breakout")],
            Timestamp::now(),
            "0.1.0".to_string(),
        );
        assert!(result.is_ok());
        assert!(result.unwrap().prices().is_some());
    }

    #[test]
    fn actionable_signal_without_reasons_is_rejected() {
        let (name, version) = strategy();
        let result = TradeSignal::actionable(
            ids(),
            Symbol::new("BTCUSDT").unwrap(),
            Timeframe::M5,
            ActionableSide::Buy,
            name,
            version,
            MarketRegime::TrendingUp,
            EntryPrice::new(Price::new(dec!(100)).unwrap()),
            StopPrice::new(Price::new(dec!(95)).unwrap()),
            TargetPrice::new(Price::new(dec!(110)).unwrap()),
            Confidence::new(dec!(0.7)).unwrap(),
            vec![],
            Timestamp::now(),
            "0.1.0".to_string(),
        );
        assert_eq!(result, Err(SignalError::MissingReasons));
    }

    #[test]
    fn hold_signal_omits_prices() {
        let (name, version) = strategy();
        let signal = TradeSignal::hold(
            ids(),
            Symbol::new("BTCUSDT").unwrap(),
            Timeframe::M5,
            name,
            version,
            MarketRegime::Ranging,
            Confidence::new(dec!(0.4)).unwrap(),
            vec![Reason::new("conflicting signals")],
            Timestamp::now(),
            "0.1.0".to_string(),
        )
        .unwrap();
        assert_eq!(signal.action(), SignalAction::Hold);
        assert!(signal.prices().is_none());
    }
}
