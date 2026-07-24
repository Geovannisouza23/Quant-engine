use std::fmt;

/// A single, human-readable justification contributing to a signal,
/// regime classification, or ensemble decision. Kept as a thin newtype
/// (rather than a bare `String`) so call sites can't accidentally pass a
/// symbol or strategy name where a reason is expected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reason(String);

impl Reason {
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl From<&str> for Reason {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}

impl From<String> for Reason {
    fn from(value: String) -> Self {
        Self::new(value)
    }
}
