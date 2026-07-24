use rust_decimal::Decimal;

use super::parameter_set::ParameterSet;
use super::search_space::SearchSpace;

/// A minimal, dependency-free deterministic PRNG (SplitMix64) — pulling
/// in the `rand` crate for this would be a heavyweight dependency for
/// "pick a reproducible pseudo-random index," and determinism (the same
/// `seed` always producing the same sample) is a hard requirement here,
/// not an incidental property.
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }

    fn next_index(&mut self, len: usize) -> usize {
        if len == 0 {
            0
        } else {
            (self.next_u64() % len as u64) as usize
        }
    }
}

/// Samples `max_iterations` points from a `SearchSpace` uniformly at
/// random (with replacement) over each parameter's discretized value
/// set, seeded for reproducibility.
pub struct RandomSearch {
    pub seed: u64,
}

impl RandomSearch {
    pub fn generate(&self, space: &SearchSpace, max_iterations: usize) -> Vec<ParameterSet> {
        let axes: Vec<(&str, Vec<Decimal>)> = space
            .parameters()
            .iter()
            .map(|(name, range)| (name.as_str(), range.values()))
            .collect();
        if axes.iter().any(|(_, values)| values.is_empty()) {
            return Vec::new();
        }

        let mut rng = SplitMix64::new(self.seed);
        (0..max_iterations)
            .map(|_| {
                let values: Vec<(String, Decimal)> = axes
                    .iter()
                    .map(|(name, values)| {
                        let index = rng.next_index(values.len());
                        #[allow(clippy::indexing_slicing)]
                        (name.to_string(), values[index])
                    })
                    .collect();
                ParameterSet::new(values)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;

    use super::*;
    use crate::domain::optimizer::search_space::ParameterRange;

    #[test]
    fn same_seed_produces_the_same_sample() {
        let space = SearchSpace::new(vec![(
            "period".to_string(),
            ParameterRange::Continuous {
                min: dec!(5),
                max: dec!(50),
                step: dec!(1),
            },
        )])
        .unwrap();
        let a = RandomSearch { seed: 42 }.generate(&space, 20);
        let b = RandomSearch { seed: 42 }.generate(&space, 20);
        assert_eq!(a, b);
    }

    #[test]
    fn different_seeds_usually_diverge() {
        let space = SearchSpace::new(vec![(
            "period".to_string(),
            ParameterRange::Continuous {
                min: dec!(5),
                max: dec!(500),
                step: dec!(1),
            },
        )])
        .unwrap();
        let a = RandomSearch { seed: 1 }.generate(&space, 20);
        let b = RandomSearch { seed: 2 }.generate(&space, 20);
        assert_ne!(a, b);
    }

    #[test]
    fn produces_requested_iteration_count() {
        let space = SearchSpace::new(vec![(
            "x".to_string(),
            ParameterRange::Discrete {
                choices: vec![dec!(1), dec!(2)],
            },
        )])
        .unwrap();
        let result = RandomSearch { seed: 7 }.generate(&space, 15);
        assert_eq!(result.len(), 15);
    }
}
