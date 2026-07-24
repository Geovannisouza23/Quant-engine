use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::domain::shared::Timestamp;

use super::parameter_set::ParameterSet;

/// `Serialize`/`Deserialize` derived for the Postgres-JSONB-persistence
/// reason documented on `domain::shared::Price`. `objective_name` is a
/// plain `String` (not `&'static str`) specifically so this type can
/// round-trip through an owned deserializer — nothing about the
/// objective's identity actually needs a `'static` borrow.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptimizationResult {
    pub best_parameter_set: ParameterSet,
    pub score: Decimal,
    pub all_evaluated: Vec<(ParameterSet, Decimal)>,
    pub objective_name: String,
    pub generated_at: Timestamp,
}

impl OptimizationResult {
    /// Builds a result from already-scored candidates, picking the
    /// highest score deterministically (ties broken by the earliest
    /// candidate in `evaluated`'s given order).
    pub fn from_evaluated(
        evaluated: Vec<(ParameterSet, Decimal)>,
        objective_name: impl Into<String>,
        generated_at: Timestamp,
    ) -> Option<Self> {
        let (best_set, best_score) = evaluated
            .iter()
            .enumerate()
            .max_by(|(ia, (_, a)), (ib, (_, b))| a.cmp(b).then(ib.cmp(ia)))
            .map(|(_, (set, score))| (set.clone(), *score))?;
        Some(Self {
            best_parameter_set: best_set,
            score: best_score,
            all_evaluated: evaluated,
            objective_name: objective_name.into(),
            generated_at,
        })
    }

    /// The top `n` candidates by score, descending.
    pub fn top_n(&self, n: usize) -> Vec<&(ParameterSet, Decimal)> {
        let mut sorted: Vec<&(ParameterSet, Decimal)> = self.all_evaluated.iter().collect();
        sorted.sort_by(|(_, a), (_, b)| b.cmp(a));
        sorted.into_iter().take(n).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_highest_scoring_candidate() {
        let evaluated = vec![
            (
                ParameterSet::new(vec![("period".to_string(), Decimal::from(10))]),
                Decimal::from(5),
            ),
            (
                ParameterSet::new(vec![("period".to_string(), Decimal::from(20))]),
                Decimal::from(9),
            ),
            (
                ParameterSet::new(vec![("period".to_string(), Decimal::from(30))]),
                Decimal::from(3),
            ),
        ];
        let result =
            OptimizationResult::from_evaluated(evaluated, "net_profit", Timestamp::now()).unwrap();
        assert_eq!(result.score, Decimal::from(9));
        assert_eq!(
            result.best_parameter_set.get("period"),
            Some(Decimal::from(20))
        );
    }

    #[test]
    fn empty_evaluation_set_yields_none() {
        assert!(
            OptimizationResult::from_evaluated(vec![], "net_profit", Timestamp::now()).is_none()
        );
    }
}
