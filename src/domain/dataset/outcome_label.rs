use rust_decimal::Decimal;

use crate::domain::market::MarketRegime;

use super::dataset_version::LabelVersion;

/// The label set computed for one `TrainingRecord`, produced by
/// `domain::services::label_calculator` — never computed from data at or
/// after the label horizon start using information available before the
/// feature cutoff (that would be leakage; see `label_calculator`'s
/// explicit `feature_cutoff`/`label_horizon_start` guard).
#[derive(Debug, Clone)]
pub struct OutcomeLabel {
    pub label_version: LabelVersion,
    pub take_profit_before_stop: Option<bool>,
    pub stop_before_take_profit: Option<bool>,
    pub forward_return_n_candles: Option<Decimal>,
    pub max_favorable_excursion: Option<Decimal>,
    pub max_adverse_excursion: Option<Decimal>,
    pub net_return: Option<Decimal>,
    pub profitable_trade: Option<bool>,
    pub future_regime: Option<MarketRegime>,
    pub future_volatility: Option<Decimal>,
    pub observed_slippage: Option<Decimal>,
}
