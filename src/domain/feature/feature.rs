use super::feature_name::FeatureName;
use super::feature_value::FeatureValue;

/// One named feature observation. `value` is `None` exactly when the
/// feature's `FeatureSchema` declares it `nullable` and there wasn't
/// enough warm-up history to compute it yet (e.g. `Ema200` before 200
/// candles exist) — never a sentinel like `0` or an empty string.
#[derive(Debug, Clone, PartialEq)]
pub struct Feature {
    pub name: FeatureName,
    pub value: Option<FeatureValue>,
}

impl Feature {
    pub fn new(name: FeatureName, value: Option<FeatureValue>) -> Self {
        Self { name, value }
    }

    pub fn present(name: FeatureName, value: FeatureValue) -> Self {
        Self {
            name,
            value: Some(value),
        }
    }

    pub fn missing(name: FeatureName) -> Self {
        Self { name, value: None }
    }
}
