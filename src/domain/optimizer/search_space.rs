use rust_decimal::Decimal;

use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum SearchSpaceError {
    #[error("parameter '{name}' has no valid values (empty choice set or min > max)")]
    EmptyRange { name: String },
    #[error("parameter '{name}' has a non-positive step")]
    InvalidStep { name: String },
}

/// One parameter's allowed values — either a stepped continuous range or
/// a discrete choice set. Kept in `SearchSpace` as a `Vec`, never a
/// `HashMap`, so grid/random generation is reproducible in a fixed order.
#[derive(Debug, Clone)]
pub enum ParameterRange {
    Continuous {
        min: Decimal,
        max: Decimal,
        step: Decimal,
    },
    Discrete {
        choices: Vec<Decimal>,
    },
}

impl ParameterRange {
    fn validate(&self, name: &str) -> Result<(), SearchSpaceError> {
        match self {
            Self::Continuous { min, max, step } => {
                if step <= &Decimal::ZERO {
                    return Err(SearchSpaceError::InvalidStep {
                        name: name.to_string(),
                    });
                }
                if min > max {
                    return Err(SearchSpaceError::EmptyRange {
                        name: name.to_string(),
                    });
                }
                Ok(())
            }
            Self::Discrete { choices } => {
                if choices.is_empty() {
                    return Err(SearchSpaceError::EmptyRange {
                        name: name.to_string(),
                    });
                }
                Ok(())
            }
        }
    }

    /// All values this range can take, in ascending/insertion order.
    pub fn values(&self) -> Vec<Decimal> {
        match self {
            Self::Continuous { min, max, step } => {
                let mut values = Vec::new();
                let mut current = *min;
                while current <= *max {
                    values.push(current);
                    current += *step;
                }
                values
            }
            Self::Discrete { choices } => choices.clone(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct SearchSpace {
    parameters: Vec<(String, ParameterRange)>,
}

impl SearchSpace {
    pub fn new(parameters: Vec<(String, ParameterRange)>) -> Result<Self, SearchSpaceError> {
        for (name, range) in &parameters {
            range.validate(name)?;
        }
        Ok(Self { parameters })
    }

    pub fn parameters(&self) -> &[(String, ParameterRange)] {
        &self.parameters
    }

    pub fn dimensions(&self) -> usize {
        self.parameters.len()
    }

    /// The total number of distinct combinations a full grid search would
    /// enumerate — used to decide whether a grid search is feasible
    /// before generating it.
    pub fn combination_count(&self) -> usize {
        self.parameters
            .iter()
            .map(|(_, range)| range.values().len().max(1))
            .product()
    }
}
