use std::collections::HashMap;
use std::sync::Arc;

use thiserror::Error;

use super::strategy::{StrategyName, TradingStrategy};

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum StrategyRegistryError {
    #[error("a strategy named '{0}' is already registered")]
    DuplicateName(String),
    #[error("no strategy named '{0}' is registered")]
    NotFound(String),
}

#[derive(Debug, Clone, Copy)]
pub struct StrategyMetadata<'a> {
    pub name: &'a str,
    pub version: &'a str,
    pub minimum_candles: usize,
}

/// Registers and resolves strategies by name. Built once, explicitly, in
/// the composition root (`src/app`) and injected into use cases —
/// deliberately **not** a global/`static`/service-locator: nothing in
/// `domain` or `application` reaches for a strategy by any means other
/// than a `StrategyRegistry` value it was handed.
pub struct StrategyRegistry {
    strategies: HashMap<String, Arc<dyn TradingStrategy>>,
    // Preserves registration order for deterministic iteration via
    // `all()` — a `HashMap`'s own iteration order is not stable.
    order: Vec<String>,
}

impl StrategyRegistry {
    pub fn new() -> Self {
        Self {
            strategies: HashMap::new(),
            order: Vec::new(),
        }
    }

    pub fn register(
        &mut self,
        strategy: Arc<dyn TradingStrategy>,
    ) -> Result<(), StrategyRegistryError> {
        let key = strategy.name().as_str().to_string();
        if self.strategies.contains_key(&key) {
            return Err(StrategyRegistryError::DuplicateName(key));
        }
        self.order.push(key.clone());
        self.strategies.insert(key, strategy);
        Ok(())
    }

    pub fn get(&self, name: &str) -> Option<Arc<dyn TradingStrategy>> {
        self.strategies.get(name).cloned()
    }

    pub fn require(&self, name: &str) -> Result<Arc<dyn TradingStrategy>, StrategyRegistryError> {
        self.get(name)
            .ok_or_else(|| StrategyRegistryError::NotFound(name.to_string()))
    }

    pub fn contains(&self, name: &StrategyName) -> bool {
        self.strategies.contains_key(name.as_str())
    }

    /// All registered strategies, in registration order.
    pub fn all(&self) -> impl Iterator<Item = Arc<dyn TradingStrategy>> + '_ {
        #[allow(clippy::indexing_slicing)]
        self.order
            .iter()
            .map(move |name| self.strategies[name].clone())
    }

    pub fn metadata(&self) -> Vec<StrategyMetadata<'_>> {
        self.order
            .iter()
            .filter_map(|name| self.strategies.get(name))
            .map(|s| StrategyMetadata {
                name: s.name().as_str(),
                version: s.version().as_str(),
                minimum_candles: s.minimum_candles(),
            })
            .collect()
    }
}

impl Default for StrategyRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;

    use super::*;
    use crate::domain::services::{AtrStop, RiskRewardTarget};
    use crate::domain::strategy::momentum::MomentumStrategy;

    #[test]
    fn rejects_duplicate_registration() {
        let mut registry = StrategyRegistry::new();
        let make = || {
            Arc::new(MomentumStrategy::new(
                Box::new(AtrStop {
                    period: 14,
                    multiplier: dec!(2),
                }),
                Box::new(RiskRewardTarget { ratio: dec!(2) }),
            )) as Arc<dyn TradingStrategy>
        };
        registry.register(make()).unwrap();
        assert!(matches!(
            registry.register(make()),
            Err(StrategyRegistryError::DuplicateName(_))
        ));
    }

    #[test]
    fn resolves_registered_strategy_by_name() {
        let mut registry = StrategyRegistry::new();
        registry
            .register(Arc::new(MomentumStrategy::new(
                Box::new(AtrStop {
                    period: 14,
                    multiplier: dec!(2),
                }),
                Box::new(RiskRewardTarget { ratio: dec!(2) }),
            )))
            .unwrap();
        assert!(registry.get("momentum").is_some());
        assert!(registry.get("does-not-exist").is_none());
    }
}
