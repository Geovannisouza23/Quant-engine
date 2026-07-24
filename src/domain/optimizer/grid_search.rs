use super::parameter_set::ParameterSet;
use super::search_space::SearchSpace;

/// Enumerates the full cartesian product of a `SearchSpace`'s parameter
/// values, truncated to `max_iterations` (in generation order — a grid
/// search that can't cover the whole space just covers its first
/// `max_iterations` combinations, deterministically, not a random
/// subset).
pub struct GridSearch;

impl GridSearch {
    pub fn generate(&self, space: &SearchSpace, max_iterations: usize) -> Vec<ParameterSet> {
        let axes: Vec<(&str, Vec<rust_decimal::Decimal>)> = space
            .parameters()
            .iter()
            .map(|(name, range)| (name.as_str(), range.values()))
            .collect();
        if axes.iter().any(|(_, values)| values.is_empty()) {
            return Vec::new();
        }

        let mut combinations: Vec<Vec<(String, rust_decimal::Decimal)>> = vec![Vec::new()];
        for (name, values) in &axes {
            let mut next = Vec::with_capacity(combinations.len() * values.len());
            for combo in &combinations {
                for &value in values {
                    let mut extended = combo.clone();
                    extended.push((name.to_string(), value));
                    next.push(extended);
                    if next.len() >= max_iterations {
                        return next.into_iter().map(ParameterSet::new).collect();
                    }
                }
            }
            combinations = next;
        }
        combinations.into_iter().map(ParameterSet::new).collect()
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;

    use super::*;
    use crate::domain::optimizer::search_space::ParameterRange;

    #[test]
    fn generates_full_cartesian_product() {
        let space = SearchSpace::new(vec![
            (
                "period".to_string(),
                ParameterRange::Discrete {
                    choices: vec![dec!(10), dec!(20)],
                },
            ),
            (
                "multiplier".to_string(),
                ParameterRange::Discrete {
                    choices: vec![dec!(1), dec!(2), dec!(3)],
                },
            ),
        ])
        .unwrap();
        let combos = GridSearch.generate(&space, 100);
        assert_eq!(combos.len(), 6);
    }

    #[test]
    fn respects_max_iterations_cap() {
        let space = SearchSpace::new(vec![(
            "period".to_string(),
            ParameterRange::Discrete {
                choices: vec![dec!(1), dec!(2), dec!(3), dec!(4), dec!(5)],
            },
        )])
        .unwrap();
        let combos = GridSearch.generate(&space, 3);
        assert_eq!(combos.len(), 3);
    }
}
