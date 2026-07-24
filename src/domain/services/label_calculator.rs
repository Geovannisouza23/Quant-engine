use rust_decimal::Decimal;
use thiserror::Error;

use crate::domain::dataset::{LabelVersion, OutcomeLabel};
use crate::domain::market::Candle;
use crate::domain::shared::{Price, Timestamp, checked_div};
use crate::domain::signal::ActionableSide;

use super::RegimeDetector;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum LabelError {
    #[error(
        "feature cutoff ({feature_cutoff}) must be strictly before the label horizon start ({label_horizon_start}) — labeling would leak future information into the feature"
    )]
    CutoffNotBeforeLabelHorizon {
        feature_cutoff: String,
        label_horizon_start: String,
    },
}

/// Everything `calculate_label` needs. `candles` is the *full* series
/// including bars after `label_horizon_start` — deliberately, since
/// computing a label is exactly the one place forward data is supposed
/// to be used. The anti-leakage guarantee comes not from withholding
/// forward candles here, but from the explicit
/// `feature_cutoff < label_horizon_start` check this function refuses to
/// skip, and from `domain::services::feature_calculator` never being
/// called with data past its own cutoff in the first place.
pub struct LabelContext<'a> {
    pub candles: &'a [Candle],
    pub feature_cutoff: Timestamp,
    pub label_horizon_start: Timestamp,
    pub label_horizon_candles: usize,
    pub entry_price: Option<Price>,
    pub stop_price: Option<Price>,
    pub target_price: Option<Price>,
    pub side: Option<ActionableSide>,
    pub regime_detector: Option<&'a dyn RegimeDetector>,
}

pub fn calculate_label(
    ctx: &LabelContext,
    label_version: LabelVersion,
) -> Result<OutcomeLabel, LabelError> {
    if ctx.feature_cutoff.value() >= ctx.label_horizon_start.value() {
        return Err(LabelError::CutoffNotBeforeLabelHorizon {
            feature_cutoff: ctx.feature_cutoff.to_string(),
            label_horizon_start: ctx.label_horizon_start.to_string(),
        });
    }

    let horizon_start_index = ctx
        .candles
        .iter()
        .position(|c| c.close_time().value() >= ctx.label_horizon_start.value());
    let Some(start_index) = horizon_start_index else {
        // No forward data exists yet (e.g. labeling requested too early)
        // — every label is legitimately unknown, not a leakage error.
        return Ok(empty_label(label_version));
    };
    let end_index = (start_index + ctx.label_horizon_candles).min(ctx.candles.len());
    if start_index >= end_index {
        return Ok(empty_label(label_version));
    }
    #[allow(clippy::indexing_slicing)]
    let forward_window = &ctx.candles[start_index..end_index];

    let cutoff_close = ctx
        .candles
        .iter()
        .rev()
        .find(|c| c.close_time().value() <= ctx.feature_cutoff.value())
        .map(|c| c.close().value());

    let forward_return_n_candles = match (cutoff_close, forward_window.last()) {
        (Some(base), Some(last)) => checked_div(last.close().value() - base, base),
        _ => None,
    };

    let (mut mfe, mut mae) = (Decimal::ZERO, Decimal::ZERO);
    let (mut tp_first, mut sl_first) = (None, None);
    if let (Some(entry), Some(side)) = (ctx.entry_price, ctx.side) {
        for candle in forward_window {
            let (favorable, adverse) = match side {
                ActionableSide::Buy => (
                    candle.high().value() - entry.value(),
                    entry.value() - candle.low().value(),
                ),
                ActionableSide::Sell => (
                    entry.value() - candle.low().value(),
                    candle.high().value() - entry.value(),
                ),
            };
            mfe = mfe.max(favorable);
            mae = mae.max(adverse);

            if tp_first.is_none()
                && sl_first.is_none()
                && let (Some(stop), Some(target)) = (ctx.stop_price, ctx.target_price)
            {
                let (stop_touched, target_touched) = match side {
                    ActionableSide::Buy => (
                        candle.low().value() <= stop.value(),
                        candle.high().value() >= target.value(),
                    ),
                    ActionableSide::Sell => (
                        candle.high().value() >= stop.value(),
                        candle.low().value() <= target.value(),
                    ),
                };
                if stop_touched && !target_touched {
                    sl_first = Some(true);
                    tp_first = Some(false);
                } else if target_touched && !stop_touched {
                    tp_first = Some(true);
                    sl_first = Some(false);
                } else if stop_touched && target_touched {
                    // Ambiguous same-bar touch — conservative: stop wins,
                    // consistent with `ConservativeExecution`'s tie-break.
                    sl_first = Some(true);
                    tp_first = Some(false);
                }
            }
        }
    }

    let net_return = match (ctx.entry_price, forward_window.last(), ctx.side) {
        (Some(entry), Some(last), Some(side)) => {
            let diff = match side {
                ActionableSide::Buy => last.close().value() - entry.value(),
                ActionableSide::Sell => entry.value() - last.close().value(),
            };
            checked_div(diff, entry.value())
        }
        _ => None,
    };

    let future_volatility = realized_volatility(forward_window);
    let future_regime = ctx
        .regime_detector
        .and_then(|detector| detector.detect(forward_window, None).ok())
        .map(|d| d.regime);

    Ok(OutcomeLabel {
        label_version,
        take_profit_before_stop: tp_first,
        stop_before_take_profit: sl_first,
        forward_return_n_candles,
        max_favorable_excursion: if ctx.entry_price.is_some() {
            Some(mfe)
        } else {
            None
        },
        max_adverse_excursion: if ctx.entry_price.is_some() {
            Some(mae)
        } else {
            None
        },
        net_return,
        profitable_trade: net_return.map(|r| r > Decimal::ZERO),
        future_regime,
        future_volatility,
        observed_slippage: None, // populated by the use case from the reported `DecisionOutcome`, not derivable from market data alone
    })
}

fn empty_label(label_version: LabelVersion) -> OutcomeLabel {
    OutcomeLabel {
        label_version,
        take_profit_before_stop: None,
        stop_before_take_profit: None,
        forward_return_n_candles: None,
        max_favorable_excursion: None,
        max_adverse_excursion: None,
        net_return: None,
        profitable_trade: None,
        future_regime: None,
        future_volatility: None,
        observed_slippage: None,
    }
}

fn realized_volatility(window: &[Candle]) -> Option<Decimal> {
    if window.len() < 2 {
        return None;
    }
    let returns: Vec<Decimal> = window
        .windows(2)
        .filter_map(|w| {
            checked_div(
                w[1].close().value() - w[0].close().value(),
                w[0].close().value(),
            )
        })
        .collect();
    if returns.is_empty() {
        return None;
    }
    let n = Decimal::from(returns.len());
    let mean = checked_div(returns.iter().sum(), n)?;
    let variance = checked_div(returns.iter().map(|r| (*r - mean) * (*r - mean)).sum(), n)?;
    use rust_decimal::MathematicalOps;
    variance.sqrt()
}

#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;

    use super::*;
    use crate::domain::market::{Symbol, Timeframe};
    use crate::domain::shared::Quantity;

    fn candle(minute: i64, close: Decimal) -> Candle {
        let open_time = Timestamp::new(chrono::DateTime::from_timestamp(minute * 60, 0).unwrap());
        let close_time =
            Timestamp::new(chrono::DateTime::from_timestamp((minute + 1) * 60, 0).unwrap());
        Candle::new(
            Symbol::new("BTCUSDT").unwrap(),
            Timeframe::M1,
            open_time,
            close_time,
            Price::new(close).unwrap(),
            Price::new(close + dec!(3)).unwrap(),
            Price::new((close - dec!(3)).max(dec!(0.01))).unwrap(),
            Price::new(close).unwrap(),
            Quantity::new(dec!(1)).unwrap(),
            true,
        )
        .unwrap()
    }

    #[test]
    fn refuses_when_cutoff_is_not_before_horizon() {
        let candles = vec![candle(0, dec!(100))];
        let ts = Timestamp::now();
        let ctx = LabelContext {
            candles: &candles,
            feature_cutoff: ts,
            label_horizon_start: ts,
            label_horizon_candles: 5,
            entry_price: None,
            stop_price: None,
            target_price: None,
            side: None,
            regime_detector: None,
        };
        let result = calculate_label(&ctx, LabelVersion::new("v1").unwrap());
        assert!(matches!(
            result,
            Err(LabelError::CutoffNotBeforeLabelHorizon { .. })
        ));
    }

    #[test]
    fn refuses_when_cutoff_is_after_horizon() {
        let candles = vec![candle(0, dec!(100))];
        let cutoff = Timestamp::new(chrono::DateTime::from_timestamp(1000, 0).unwrap());
        let horizon = Timestamp::new(chrono::DateTime::from_timestamp(500, 0).unwrap());
        let ctx = LabelContext {
            candles: &candles,
            feature_cutoff: cutoff,
            label_horizon_start: horizon,
            label_horizon_candles: 5,
            entry_price: None,
            stop_price: None,
            target_price: None,
            side: None,
            regime_detector: None,
        };
        assert!(calculate_label(&ctx, LabelVersion::new("v1").unwrap()).is_err());
    }

    #[test]
    fn computes_forward_return_over_the_horizon() {
        let candles: Vec<Candle> = (0..20)
            .map(|i| candle(i, dec!(100) + Decimal::from(i)))
            .collect();
        let cutoff = candles[9].close_time();
        let horizon_start = candles[10].close_time();
        let ctx = LabelContext {
            candles: &candles,
            feature_cutoff: cutoff,
            label_horizon_start: horizon_start,
            label_horizon_candles: 5,
            entry_price: Some(candles[9].close()),
            stop_price: None,
            target_price: None,
            side: Some(ActionableSide::Buy),
            regime_detector: None,
        };
        let label = calculate_label(&ctx, LabelVersion::new("v1").unwrap()).unwrap();
        assert!(label.forward_return_n_candles.unwrap() > Decimal::ZERO);
        assert_eq!(label.profitable_trade, Some(true));
    }

    #[test]
    fn no_forward_data_yields_empty_label_not_error() {
        let candles: Vec<Candle> = (0..5).map(|i| candle(i, dec!(100))).collect();
        let cutoff = candles[4].close_time();
        let horizon_start = Timestamp::new(cutoff.value() + chrono::Duration::hours(10));
        let ctx = LabelContext {
            candles: &candles,
            feature_cutoff: cutoff,
            label_horizon_start: horizon_start,
            label_horizon_candles: 5,
            entry_price: None,
            stop_price: None,
            target_price: None,
            side: None,
            regime_detector: None,
        };
        let label = calculate_label(&ctx, LabelVersion::new("v1").unwrap()).unwrap();
        assert!(label.forward_return_n_candles.is_none());
    }
}
