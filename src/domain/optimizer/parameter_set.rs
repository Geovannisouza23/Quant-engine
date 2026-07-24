use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

/// A concrete point sampled from a `SearchSpace` — one candidate
/// parameter assignment to backtest. `Vec`-backed, never a `HashMap`,
/// for the same determinism reason as `SearchSpace` itself.
/// `Serialize`/`Deserialize` derived for the Postgres-JSONB-persistence
/// reason documented on `domain::shared::Price`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParameterSet {
    values: Vec<(String, Decimal)>,
}

impl ParameterSet {
    pub fn new(values: Vec<(String, Decimal)>) -> Self {
        Self { values }
    }

    pub fn get(&self, name: &str) -> Option<Decimal> {
        self.values.iter().find(|(n, _)| n == name).map(|(_, v)| *v)
    }

    pub fn entries(&self) -> &[(String, Decimal)] {
        &self.values
    }
}
