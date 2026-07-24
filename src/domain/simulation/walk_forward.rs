use std::ops::Range;

use rust_decimal::Decimal;

use super::result::SimulationResult;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowMode {
    /// The training window slides forward by `step` each iteration,
    /// always covering exactly `train_size` candles.
    Rolling,
    /// The training window always starts at index 0 and grows by `step`
    /// each iteration — every window sees strictly more history than
    /// the last.
    Expanding,
}

#[derive(Debug, Clone, Copy)]
pub struct WalkForwardConfig {
    pub mode: WindowMode,
    pub train_size: usize,
    pub validation_size: usize,
    pub step: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalkForwardWindow {
    pub train_range: Range<usize>,
    pub validation_range: Range<usize>,
}

/// Generates rolling/expanding train/validation window pairs over
/// `total_candles`. Every `validation_range` starts exactly where its
/// `train_range` ends and never overlaps it — a strategy evaluated on a
/// window's validation range never trains on data from that same range.
pub fn generate_windows(
    total_candles: usize,
    config: &WalkForwardConfig,
) -> Vec<WalkForwardWindow> {
    let mut windows = Vec::new();
    let mut iteration = 0usize;
    loop {
        let train_start = match config.mode {
            WindowMode::Rolling => iteration * config.step,
            WindowMode::Expanding => 0,
        };
        let train_size = match config.mode {
            WindowMode::Rolling => config.train_size,
            WindowMode::Expanding => config.train_size + iteration * config.step,
        };
        let train_end = train_start + train_size;
        let validation_end = train_end + config.validation_size;
        if validation_end > total_candles || train_size == 0 {
            break;
        }
        windows.push(WalkForwardWindow {
            train_range: train_start..train_end,
            validation_range: train_end..validation_end,
        });
        iteration += 1;
    }
    windows
}

/// Aggregates the out-of-sample (validation-window) scores from a
/// walk-forward run into a distributional summary — the "comparison
/// across windows" the spec asks for.
pub fn aggregate_out_of_sample(scores: &[Decimal]) -> Option<SimulationResult> {
    SimulationResult::from_samples(scores)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rolling_windows_never_overlap_train_and_validation() {
        let config = WalkForwardConfig {
            mode: WindowMode::Rolling,
            train_size: 100,
            validation_size: 20,
            step: 20,
        };
        let windows = generate_windows(300, &config);
        assert!(!windows.is_empty());
        for w in &windows {
            assert_eq!(w.train_range.end, w.validation_range.start);
        }
    }

    #[test]
    fn expanding_windows_grow_train_size_each_iteration() {
        let config = WalkForwardConfig {
            mode: WindowMode::Expanding,
            train_size: 50,
            validation_size: 10,
            step: 10,
        };
        let windows = generate_windows(200, &config);
        assert!(windows.len() >= 2);
        for pair in windows.windows(2) {
            let sizes: Vec<usize> = pair.iter().map(|w| w.train_range.len()).collect();
            assert!(sizes[1] > sizes[0]);
        }
    }

    #[test]
    fn insufficient_data_yields_no_windows() {
        let config = WalkForwardConfig {
            mode: WindowMode::Rolling,
            train_size: 1000,
            validation_size: 100,
            step: 50,
        };
        assert!(generate_windows(50, &config).is_empty());
    }
}
