use std::sync::Arc;

use async_trait::async_trait;

use crate::application::ApplicationError;
use crate::application::dto::{AnalyzeMarketRegimeRequestDto, AnalyzeMarketRegimeResponseDto};
use crate::application::mapper::market_mapper::candle_from_dto;
use crate::application::mapper::signal_mapper::market_regime_to_str;
use crate::application::ports::input::AnalyzeRegimePort;
use crate::application::ports::output::Clock;
use crate::domain::market::{Candle, CandleSeries};
use crate::domain::services::RegimeDetector;
use crate::domain::signal::valid_until;

pub struct AnalyzeMarketRegimeUseCase {
    regime_detector: Arc<dyn RegimeDetector>,
    clock: Arc<dyn Clock>,
}

impl AnalyzeMarketRegimeUseCase {
    pub fn new(regime_detector: Arc<dyn RegimeDetector>, clock: Arc<dyn Clock>) -> Self {
        Self {
            regime_detector,
            clock,
        }
    }
}

#[async_trait]
impl AnalyzeRegimePort for AnalyzeMarketRegimeUseCase {
    async fn execute(
        &self,
        request: AnalyzeMarketRegimeRequestDto,
    ) -> Result<AnalyzeMarketRegimeResponseDto, ApplicationError> {
        let candles: Vec<Candle> = request
            .candles
            .iter()
            .map(candle_from_dto)
            .collect::<Result<_, _>>()?;
        let series = CandleSeries::new(candles)?;
        let detection = self.regime_detector.detect(series.candles(), None)?;
        let now = self.clock.now();
        let timeframe = series.timeframe();

        Ok(AnalyzeMarketRegimeResponseDto {
            regime: market_regime_to_str(detection.regime).to_string(),
            confidence: detection.confidence.to_string(),
            reasons: detection.reasons.iter().map(|r| r.to_string()).collect(),
            indicators_used: detection.indicators_used,
            detector_version: detection.detector_version,
            created_at: now.value(),
            valid_until: valid_until(now, timeframe).value(),
        })
    }
}
