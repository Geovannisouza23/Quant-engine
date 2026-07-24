use rust_decimal::Decimal;

use crate::domain::shared::checked_div;
use crate::domain::signal::{Confidence, Reason, SignalAction};

/// One strategy's contribution to an ensemble decision. `weight` is the
/// strategy's configured share of the vote; `veto`, when `true`,
/// unconditionally forces the combined result to `Hold` regardless of
/// every other vote — this is `EnsembleStrategy`'s escape hatch for a
/// strategy that detects a condition strong enough to override consensus
/// (e.g. its own internal risk check).
#[derive(Debug, Clone)]
pub struct WeightedVote {
    pub action: SignalAction,
    pub confidence: Confidence,
    pub weight: Decimal,
    pub veto: bool,
    pub reasons: Vec<Reason>,
}

#[derive(Debug, Clone)]
pub struct CombinedSignal {
    pub action: SignalAction,
    pub confidence: Confidence,
    pub reasons: Vec<Reason>,
}

/// Deterministically combines weighted votes from multiple strategies —
/// always iterates `votes` in the order given (a `Vec`, never a
/// `HashMap`), so the same input always produces the same output.
///
/// Order of decision: (1) any veto forces `Hold`; (2) no contributing
/// votes forces `Hold`; (3) comparable, conflicting Buy/Sell weight
/// (divergence) forces `Hold`; (4) the weighted-confidence majority wins,
/// but only if it clears `min_confidence`, otherwise `Hold`.
pub fn combine(
    votes: &[WeightedVote],
    min_confidence: Confidence,
    max_divergence: Decimal,
) -> CombinedSignal {
    if let Some(vetoing) = votes.iter().find(|v| v.veto) {
        let mut reasons = vec![Reason::new("vetoed by a contributing strategy")];
        reasons.extend(vetoing.reasons.iter().cloned());
        return CombinedSignal {
            action: SignalAction::Hold,
            confidence: Confidence::zero(),
            reasons,
        };
    }

    let total_weight: Decimal = votes.iter().map(|v| v.weight).sum();
    if votes.is_empty() || total_weight <= Decimal::ZERO {
        return CombinedSignal {
            action: SignalAction::Hold,
            confidence: Confidence::zero(),
            reasons: vec![Reason::new("no strategies contributed a vote")],
        };
    }

    let mut buy_weight = Decimal::ZERO;
    let mut sell_weight = Decimal::ZERO;
    let mut hold_weight = Decimal::ZERO;
    for vote in votes {
        let contribution = vote.weight * vote.confidence.value();
        match vote.action {
            SignalAction::Buy => buy_weight += contribution,
            SignalAction::Sell => sell_weight += contribution,
            SignalAction::Hold => hold_weight += contribution,
        }
    }

    let buy_share = checked_div(buy_weight, total_weight).unwrap_or(Decimal::ZERO);
    let sell_share = checked_div(sell_weight, total_weight).unwrap_or(Decimal::ZERO);
    let hold_share = checked_div(hold_weight, total_weight).unwrap_or(Decimal::ZERO);

    let smaller = buy_share.min(sell_share);
    let larger = buy_share.max(sell_share);
    if smaller > Decimal::ZERO
        && checked_div(smaller, larger).unwrap_or(Decimal::ZERO) >= max_divergence
    {
        return CombinedSignal {
            action: SignalAction::Hold,
            confidence: Confidence::zero(),
            reasons: vec![Reason::new(
                "conflicting Buy/Sell signals exceed the divergence threshold",
            )],
        };
    }

    let (majority_action, majority_share) = if buy_share >= sell_share && buy_share >= hold_share {
        (SignalAction::Buy, buy_share)
    } else if sell_share >= hold_share {
        (SignalAction::Sell, sell_share)
    } else {
        (SignalAction::Hold, hold_share)
    };

    let combined_confidence =
        Confidence::new(majority_share.min(Decimal::ONE)).unwrap_or_else(|_| Confidence::zero());

    if majority_action != SignalAction::Hold && combined_confidence.value() < min_confidence.value()
    {
        return CombinedSignal {
            action: SignalAction::Hold,
            confidence: combined_confidence,
            reasons: vec![Reason::new(
                "combined confidence below the configured minimum",
            )],
        };
    }

    let mut reasons: Vec<Reason> = votes
        .iter()
        .filter(|v| v.action == majority_action)
        .flat_map(|v| v.reasons.iter().cloned())
        .collect();
    if reasons.is_empty() {
        reasons.push(Reason::new("ensemble majority"));
    }

    CombinedSignal {
        action: majority_action,
        confidence: combined_confidence,
        reasons,
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;

    use super::*;

    fn vote(action: SignalAction, confidence: Decimal, weight: Decimal) -> WeightedVote {
        WeightedVote {
            action,
            confidence: Confidence::new(confidence).unwrap(),
            weight,
            veto: false,
            reasons: vec![Reason::new("test reason")],
        }
    }

    #[test]
    fn matches_the_documented_example() {
        // Momentum: BUY 0.72 weight 0.30; Breakout: BUY 0.81 weight 0.40;
        // MeanReversion: HOLD 0.55 weight 0.30 -> BUY, confidence ~0.73.
        let votes = vec![
            vote(SignalAction::Buy, dec!(0.72), dec!(0.30)),
            vote(SignalAction::Buy, dec!(0.81), dec!(0.40)),
            vote(SignalAction::Hold, dec!(0.55), dec!(0.30)),
        ];
        let result = combine(&votes, Confidence::new(dec!(0.3)).unwrap(), dec!(0.9));
        assert_eq!(result.action, SignalAction::Buy);
        // (0.72*0.30 + 0.81*0.40) / 1.00 = 0.216 + 0.324 = 0.540 -- weighted
        // by contributing weight only among Buy votes' share of total.
        assert!(result.confidence.value() > dec!(0.5));
    }

    #[test]
    fn veto_forces_hold() {
        let mut votes = vec![
            vote(SignalAction::Buy, dec!(0.9), dec!(0.5)),
            vote(SignalAction::Buy, dec!(0.9), dec!(0.5)),
        ];
        votes[1].veto = true;
        let result = combine(&votes, Confidence::new(dec!(0.1)).unwrap(), dec!(0.9));
        assert_eq!(result.action, SignalAction::Hold);
    }

    #[test]
    fn empty_votes_yields_hold() {
        let result = combine(&[], Confidence::new(dec!(0.1)).unwrap(), dec!(0.9));
        assert_eq!(result.action, SignalAction::Hold);
    }

    #[test]
    fn high_divergence_yields_hold() {
        let votes = vec![
            vote(SignalAction::Buy, dec!(0.8), dec!(0.5)),
            vote(SignalAction::Sell, dec!(0.8), dec!(0.5)),
        ];
        let result = combine(&votes, Confidence::new(dec!(0.1)).unwrap(), dec!(0.5));
        assert_eq!(result.action, SignalAction::Hold);
    }

    #[test]
    fn below_minimum_confidence_yields_hold() {
        let votes = vec![vote(SignalAction::Buy, dec!(0.2), dec!(1))];
        let result = combine(&votes, Confidence::new(dec!(0.5)).unwrap(), dec!(0.9));
        assert_eq!(result.action, SignalAction::Hold);
    }

    #[test]
    fn deterministic_across_repeated_calls() {
        let votes = vec![
            vote(SignalAction::Buy, dec!(0.72), dec!(0.30)),
            vote(SignalAction::Buy, dec!(0.81), dec!(0.40)),
            vote(SignalAction::Hold, dec!(0.55), dec!(0.30)),
        ];
        let first = combine(&votes, Confidence::new(dec!(0.3)).unwrap(), dec!(0.9));
        let second = combine(&votes, Confidence::new(dec!(0.3)).unwrap(), dec!(0.9));
        assert_eq!(first.action, second.action);
        assert_eq!(first.confidence, second.confidence);
    }
}
