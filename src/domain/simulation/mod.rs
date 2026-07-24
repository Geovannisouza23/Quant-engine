pub mod monte_carlo;
pub mod result;
pub mod stress_test;
pub mod walk_forward;

pub use monte_carlo::{MonteCarloConfig, run_monte_carlo};
pub use result::SimulationResult;
pub use stress_test::{StressScenario, apply_stress_scenario};
pub use walk_forward::{
    WalkForwardConfig, WalkForwardWindow, WindowMode, aggregate_out_of_sample, generate_windows,
};
