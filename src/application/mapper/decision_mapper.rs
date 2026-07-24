use crate::application::dto::RegisterDecisionOutcomeRequestDto;
use crate::domain::decision::{DecisionOutcome, ExitReason};
use crate::domain::shared::{Price, Quantity, Timestamp, parse_decimal_str};

use super::MappingError;

fn exit_reason_from_str(value: &str) -> Result<ExitReason, MappingError> {
    let reason = match value {
        "STOP" => ExitReason::Stop,
        "TARGET" => ExitReason::Target,
        "MANUAL_CLOSE" => ExitReason::ManualClose,
        "RISK_MANAGER_CLOSE" => ExitReason::RiskManagerClose,
        "END_OF_DATA" => ExitReason::EndOfData,
        other => {
            return Err(MappingError::InvalidEnumValue {
                field: "exit_reason",
                value: other.to_string(),
            });
        }
    };
    Ok(reason)
}

pub fn decision_outcome_from_dto(
    dto: &RegisterDecisionOutcomeRequestDto,
) -> Result<DecisionOutcome, MappingError> {
    if !dto.order_created {
        return Ok(DecisionOutcome::not_executed());
    }
    Ok(DecisionOutcome {
        order_created: dto.order_created,
        executed: dto.executed,
        entry_price: dto.entry_price.as_deref().map(Price::parse).transpose()?,
        exit_price: dto.exit_price.as_deref().map(Price::parse).transpose()?,
        quantity: dto.quantity.as_deref().map(Quantity::parse).transpose()?,
        fees: dto.fees.as_deref().map(parse_decimal_str).transpose()?,
        slippage: dto.slippage.as_deref().map(parse_decimal_str).transpose()?,
        pnl: dto.pnl.as_deref().map(parse_decimal_str).transpose()?,
        mfe: None,
        mae: None,
        exit_reason: dto
            .exit_reason
            .as_deref()
            .map(exit_reason_from_str)
            .transpose()?,
        entered_at: dto.entry_at.map(Timestamp::new),
        exited_at: dto.exit_at.map(Timestamp::new),
    })
}
