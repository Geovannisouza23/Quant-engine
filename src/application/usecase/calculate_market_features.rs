use std::sync::Arc;

use async_trait::async_trait;

use crate::application::ApplicationError;
use crate::application::dto::{CalculateFeaturesRequestDto, CalculateFeaturesResponseDto};
use crate::application::mapper::feature_mapper::feature_set_to_calculate_response_dto;
use crate::application::mapper::market_mapper::{
    candle_from_dto, funding_from_dto, news_context_from_dto, open_interest_from_dto,
    order_book_from_dto,
};
use crate::application::ports::input::CalculateFeaturesPort;
use crate::application::ports::output::{Clock, FeatureRepository, IdentifierGenerator};
use crate::domain::feature::{FeatureContext, FeatureVersion, OnlineFeaturePipeline};
use crate::domain::market::{Candle, CandleSeries, Symbol, Timeframe};
use crate::domain::services::RegimeDetector;

pub struct CalculateMarketFeaturesUseCase {
    regime_detector: Arc<dyn RegimeDetector>,
    feature_schema_version: FeatureVersion,
    clock: Arc<dyn Clock>,
    identifiers: Arc<dyn IdentifierGenerator>,
    feature_repository: Arc<dyn FeatureRepository>,
}

impl CalculateMarketFeaturesUseCase {
    pub fn new(
        regime_detector: Arc<dyn RegimeDetector>,
        feature_schema_version: FeatureVersion,
        clock: Arc<dyn Clock>,
        identifiers: Arc<dyn IdentifierGenerator>,
        feature_repository: Arc<dyn FeatureRepository>,
    ) -> Self {
        Self {
            regime_detector,
            feature_schema_version,
            clock,
            identifiers,
            feature_repository,
        }
    }
}

#[async_trait]
impl CalculateFeaturesPort for CalculateMarketFeaturesUseCase {
    async fn execute(
        &self,
        request: CalculateFeaturesRequestDto,
    ) -> Result<CalculateFeaturesResponseDto, ApplicationError> {
        let symbol = Symbol::new(&request.symbol)?;
        let timeframe = Timeframe::parse(&request.timeframe)?;
        let candles: Vec<Candle> = request
            .candles
            .iter()
            .map(candle_from_dto)
            .collect::<Result<_, _>>()?;
        let series = CandleSeries::new(candles)?;

        let news = request
            .news_context
            .as_ref()
            .map(news_context_from_dto)
            .transpose()?;
        let order_book = request
            .order_book
            .as_ref()
            .map(|dto| order_book_from_dto(&symbol, dto))
            .transpose()?;
        let funding = request
            .funding
            .as_ref()
            .map(|dto| funding_from_dto(&symbol, dto))
            .transpose()?;
        let open_interest = request
            .open_interest
            .as_ref()
            .map(|dto| open_interest_from_dto(&symbol, dto))
            .transpose()?;

        let schema_version = request
            .feature_schema_version
            .as_deref()
            .map(FeatureVersion::new)
            .transpose()?
            .unwrap_or_else(|| self.feature_schema_version.clone());

        let pipeline = OnlineFeaturePipeline {
            symbol: &symbol,
            timeframe,
            schema_version: schema_version.clone(),
            regime_detector: self.regime_detector.as_ref(),
            minimum_candles: 1,
        };
        let ctx = FeatureContext {
            candles: series.candles(),
            order_book: order_book.as_ref(),
            funding: funding.as_ref(),
            open_interest: open_interest.as_ref(),
            previous_open_interest: None,
            news: news.as_ref(),
            strategy_evaluation: None,
        };
        let feature_set_id = crate::domain::shared::Id::new(self.identifiers.new_id())?;
        let feature_set = pipeline.compute_at(&ctx, feature_set_id, self.clock.now());

        let _ = self.feature_repository.save(&feature_set).await; // best-effort lookup cache

        Ok(feature_set_to_calculate_response_dto(&feature_set))
    }
}
