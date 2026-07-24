use rust_decimal::Decimal;

use crate::domain::shared::checked_div;

/// Distributional summary of a set of simulated outcomes (Monte Carlo
/// final-equity samples, walk-forward out-of-sample scores, ...).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SimulationResult {
    pub sample_count: usize,
    pub mean: Decimal,
    pub std_dev: Decimal,
    pub min: Decimal,
    pub p5: Decimal,
    pub p50: Decimal,
    pub p95: Decimal,
    pub max: Decimal,
}

impl SimulationResult {
    /// `None` for an empty sample — never a fabricated zero-valued
    /// result for "no data."
    pub fn from_samples(samples: &[Decimal]) -> Option<Self> {
        if samples.is_empty() {
            return None;
        }
        let mut sorted = samples.to_vec();
        sorted.sort();

        let n = Decimal::from(sorted.len());
        let mean = checked_div(sorted.iter().sum(), n)?;
        let variance = checked_div(sorted.iter().map(|v| (*v - mean) * (*v - mean)).sum(), n)?;
        use rust_decimal::MathematicalOps;
        let std_dev = variance.sqrt().unwrap_or(Decimal::ZERO);

        #[allow(clippy::indexing_slicing)]
        let percentile = |p: Decimal| -> Decimal {
            let rank = (p * Decimal::from(sorted.len() - 1)).round();
            let index = rank
                .to_string()
                .parse::<usize>()
                .unwrap_or(0)
                .min(sorted.len() - 1);
            sorted[index]
        };

        Some(Self {
            sample_count: sorted.len(),
            mean,
            std_dev,
            min: *sorted.first()?,
            p5: percentile(Decimal::new(5, 2)),
            p50: percentile(Decimal::new(50, 2)),
            p95: percentile(Decimal::new(95, 2)),
            max: *sorted.last()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_samples_yield_none() {
        assert!(SimulationResult::from_samples(&[]).is_none());
    }

    #[test]
    fn percentiles_are_ordered() {
        let samples: Vec<Decimal> = (0..100).map(Decimal::from).collect();
        let result = SimulationResult::from_samples(&samples).unwrap();
        assert!(result.min <= result.p5);
        assert!(result.p5 <= result.p50);
        assert!(result.p50 <= result.p95);
        assert!(result.p95 <= result.max);
    }
}
