pub mod feature_calculator;
pub mod label_calculator;
pub mod regime_detector;
pub mod signal_combiner;
pub mod stop_calculator;
pub mod target_calculator;

pub use feature_calculator::calculate_feature_set;
pub use label_calculator::{LabelContext, LabelError, calculate_label};
pub use regime_detector::{
    DefaultRegimeDetector, RegimeDetection, RegimeDetectionError, RegimeDetector, RegimeThresholds,
};
pub use signal_combiner::{CombinedSignal, WeightedVote, combine};
pub use stop_calculator::{
    AtrStop, FixedPercentageStop, StopCalculationError, StopCalculator, StopContext, SwingStop,
    VolatilityStop,
};
pub use target_calculator::{
    AtrTarget, PrevHighLowTarget, RiskRewardTarget, SupportResistanceTarget,
    TargetCalculationError, TargetCalculator, TargetContext,
};
