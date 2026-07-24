/// Static metadata catalog for the indicators in this module — used by
/// `GetFeatureSchema`/`GetStrategyMetadata`-style introspection and by
/// documentation generation. Deliberately *not* a computation dispatcher:
/// the concrete indicator types have genuinely different `Input`/`Output`
/// shapes (`Vec<Decimal>` vs `MacdOutput` vs `BollingerBands`), so a
/// dynamic-dispatch "compute by name" API would force an artificial,
/// lossy common return type. Callers that know which indicator they want
/// construct it directly (`Ema::new(20)`); this registry only answers
/// "what indicators exist and what are their default parameters."
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndicatorMetadata {
    pub name: &'static str,
    pub description: &'static str,
    pub default_period: usize,
    pub min_lookback: usize,
}

pub const INDICATOR_CATALOG: &[IndicatorMetadata] = &[
    IndicatorMetadata {
        name: "sma",
        description: "Simple Moving Average",
        default_period: 20,
        min_lookback: 20,
    },
    IndicatorMetadata {
        name: "ema",
        description: "Exponential Moving Average",
        default_period: 20,
        min_lookback: 20,
    },
    IndicatorMetadata {
        name: "rsi",
        description: "Relative Strength Index (Wilder)",
        default_period: 14,
        min_lookback: 15,
    },
    IndicatorMetadata {
        name: "atr",
        description: "Average True Range (Wilder)",
        default_period: 14,
        min_lookback: 15,
    },
    IndicatorMetadata {
        name: "macd",
        description: "Moving Average Convergence Divergence (12/26/9)",
        default_period: 26,
        min_lookback: 35,
    },
    IndicatorMetadata {
        name: "bollinger",
        description: "Bollinger Bands (SMA +/- k * StdDev)",
        default_period: 20,
        min_lookback: 20,
    },
    IndicatorMetadata {
        name: "vwap",
        description: "Volume-Weighted Average Price",
        default_period: 20,
        min_lookback: 20,
    },
    IndicatorMetadata {
        name: "adx",
        description: "Average Directional Index (Wilder)",
        default_period: 14,
        min_lookback: 29,
    },
    IndicatorMetadata {
        name: "momentum",
        description: "Price Momentum",
        default_period: 10,
        min_lookback: 11,
    },
    IndicatorMetadata {
        name: "rate_of_change",
        description: "Rate of Change (percentage)",
        default_period: 10,
        min_lookback: 11,
    },
    IndicatorMetadata {
        name: "volume_moving_average",
        description: "Rolling average of volume",
        default_period: 20,
        min_lookback: 20,
    },
    IndicatorMetadata {
        name: "std_dev",
        description: "Standard Deviation of closes",
        default_period: 20,
        min_lookback: 20,
    },
    IndicatorMetadata {
        name: "highest_high",
        description: "Highest high over a rolling window",
        default_period: 20,
        min_lookback: 20,
    },
    IndicatorMetadata {
        name: "lowest_low",
        description: "Lowest low over a rolling window",
        default_period: 20,
        min_lookback: 20,
    },
];

pub fn find(name: &str) -> Option<&'static IndicatorMetadata> {
    INDICATOR_CATALOG.iter().find(|m| m.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_has_no_duplicate_names() {
        let mut names: Vec<&str> = INDICATOR_CATALOG.iter().map(|m| m.name).collect();
        names.sort_unstable();
        let mut deduped = names.clone();
        deduped.dedup();
        assert_eq!(names.len(), deduped.len());
    }

    #[test]
    fn find_resolves_known_indicator() {
        assert!(find("rsi").is_some());
        assert!(find("does-not-exist").is_none());
    }
}
