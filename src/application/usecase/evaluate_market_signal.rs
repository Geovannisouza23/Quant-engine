use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use chrono::Duration;
use rust_decimal::Decimal;

use crate::application::ApplicationError;
use crate::application::dto::{
    DataQualityReportDto, EvaluateSignalRequestDto, EvaluateSignalResponseDto,
};
use crate::application::mapper::market_mapper::{
    candle_from_dto, funding_from_dto, news_context_from_dto, open_interest_from_dto,
    order_book_from_dto, quality_report_to_dto,
};
use crate::application::mapper::signal_mapper::trade_signal_to_dto;
use crate::application::ports::input::EvaluateSignalPort;
use crate::application::ports::output::{
    CandleHistory, Clock, DecisionRepository, EventBus, IdentifierGenerator,
};
use crate::contracts::events::EventEnvelope;
use crate::contracts::events::v1::SignalEvaluated;
use crate::domain::dataset::TrainingRecord;
use crate::domain::decision::{DecisionContext, DecisionOutcome, QuantitativeDecision};
use crate::domain::feature::{FeatureContext, FeatureVersion, OnlineFeaturePipeline};
use crate::domain::market::{Candle, CandleSeries, MarketSnapshot, Symbol, Timeframe};
use crate::domain::services::RegimeDetector;
use crate::domain::shared::{DecisionId, Id, SignalId};
use crate::domain::signal::{
    ActionableSide, Confidence, PriceLevels, Reason, SignalAction, TradeSignal,
};
use crate::domain::strategy::{
    EnsembleStrategy, StrategyContext, StrategyParams, StrategyRegistry, TradingStrategy,
    WeightedStrategy,
};

pub struct EvaluateMarketSignalUseCase {
    strategy_registry: Arc<StrategyRegistry>,
    regime_detector: Arc<dyn RegimeDetector>,
    default_strategy_name: String,
    ensemble_min_confidence: Confidence,
    ensemble_max_divergence: Decimal,
    feature_schema_version: FeatureVersion,
    engine_version: String,
    clock: Arc<dyn Clock>,
    identifiers: Arc<dyn IdentifierGenerator>,
    event_bus: Arc<dyn EventBus>,
    decisions: Arc<dyn DecisionRepository>,
    candle_history: Arc<dyn CandleHistory>,
}

impl EvaluateMarketSignalUseCase {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        strategy_registry: Arc<StrategyRegistry>,
        regime_detector: Arc<dyn RegimeDetector>,
        default_strategy_name: impl Into<String>,
        ensemble_min_confidence: Confidence,
        ensemble_max_divergence: Decimal,
        feature_schema_version: FeatureVersion,
        engine_version: impl Into<String>,
        clock: Arc<dyn Clock>,
        identifiers: Arc<dyn IdentifierGenerator>,
        event_bus: Arc<dyn EventBus>,
        decisions: Arc<dyn DecisionRepository>,
        candle_history: Arc<dyn CandleHistory>,
    ) -> Self {
        Self {
            strategy_registry,
            regime_detector,
            default_strategy_name: default_strategy_name.into(),
            ensemble_min_confidence,
            ensemble_max_divergence,
            feature_schema_version,
            engine_version: engine_version.into(),
            clock,
            identifiers,
            event_bus,
            decisions,
            candle_history,
        }
    }

    fn resolve_strategy(
        &self,
        requested: &[String],
    ) -> Result<Arc<dyn TradingStrategy>, ApplicationError> {
        if requested.is_empty() {
            return self
                .strategy_registry
                .require(&self.default_strategy_name)
                .map_err(|e| ApplicationError::Validation(e.to_string()));
        }
        if requested.len() == 1 {
            #[allow(clippy::indexing_slicing)]
            return self
                .strategy_registry
                .require(&requested[0])
                .map_err(|e| ApplicationError::Validation(e.to_string()));
        }
        let weight =
            crate::domain::shared::checked_div(Decimal::ONE, Decimal::from(requested.len()))
                .unwrap_or(Decimal::ZERO);
        let mut members = Vec::with_capacity(requested.len());
        for name in requested {
            let strategy = self
                .strategy_registry
                .require(name)
                .map_err(|e| ApplicationError::Validation(e.to_string()))?;
            members.push(WeightedStrategy { strategy, weight });
        }
        Ok(Arc::new(EnsembleStrategy::new(
            members,
            self.ensemble_min_confidence,
            self.ensemble_max_divergence,
        )))
    }

    fn parse_params(raw: &HashMap<String, String>) -> StrategyParams {
        let mut parsed = HashMap::with_capacity(raw.len());
        for (key, value) in raw {
            if let Ok(decimal) = crate::domain::shared::parse_decimal_str(value) {
                parsed.insert(key.clone(), decimal);
            }
        }
        StrategyParams::new(parsed)
    }
}

#[async_trait]
impl EvaluateSignalPort for EvaluateMarketSignalUseCase {
    async fn execute(
        &self,
        request: EvaluateSignalRequestDto,
    ) -> Result<EvaluateSignalResponseDto, ApplicationError> {
        let symbol = Symbol::new(&request.symbol)?;
        let timeframe = Timeframe::parse(&request.timeframe)?;
        let candles: Vec<Candle> = request
            .candles
            .iter()
            .map(candle_from_dto)
            .collect::<Result<_, _>>()?;
        let series = CandleSeries::new(candles)?;
        // Unconditional and independent of whatever this call decides —
        // the live feed calls `EvaluateSignal` on every closed candle,
        // so this is how `CandleHistory` builds itself up with zero new
        // gRPC surface. Never fails/blocks the RPC (the port itself is
        // infallible by design).
        self.candle_history
            .record(&symbol, timeframe, series.candles())
            .await;

        let now = self.clock.now();
        let quality = series.validate(&symbol, timeframe, now, Duration::hours(1), 1);

        let news = request
            .news_context
            .as_ref()
            .map(news_context_from_dto)
            .transpose()?;
        let detection = self
            .regime_detector
            .detect(series.candles(), news.as_ref())?;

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

        let strategy = self.resolve_strategy(&request.requested_strategies)?;
        let params = Self::parse_params(&request.params);
        let snapshot = MarketSnapshot {
            candles: series.candles(),
            quality: quality.clone(),
            regime: detection.regime,
            order_book: order_book.as_ref(),
            funding: funding.as_ref(),
            open_interest: open_interest.as_ref(),
        };
        let context = StrategyContext {
            snapshot: &snapshot,
            recent_events: &[],
            params: &params,
        };
        let result = strategy.evaluate(&context)?;

        let signal_id: SignalId = Id::new(self.identifiers.new_id())?;
        // `proposed_levels` is the strategy's own entry/stop/target
        // proposal, carried alongside `signal` purely so it can be
        // persisted on the `TrainingRecord` below — label computation
        // (`label_pending_decisions`) needs it later and has no other
        // way to recover it once this call returns.
        let (signal, proposed_levels): (TradeSignal, Option<PriceLevels>) = match result.action {
            SignalAction::Hold => {
                let reasons = if result.reasons.is_empty() {
                    vec![Reason::new("no actionable condition met")]
                } else {
                    result.reasons.clone()
                };
                (
                    TradeSignal::hold(
                        signal_id,
                        symbol.clone(),
                        timeframe,
                        strategy.name().clone(),
                        strategy.version().clone(),
                        detection.regime,
                        result.confidence,
                        reasons,
                        now,
                        self.engine_version.clone(),
                    )?,
                    None,
                )
            }
            SignalAction::Buy | SignalAction::Sell => {
                let side = if result.action == SignalAction::Buy {
                    ActionableSide::Buy
                } else {
                    ActionableSide::Sell
                };
                let (Some(entry), Some(stop), Some(target)) =
                    (result.entry, result.stop, result.target)
                else {
                    return Err(ApplicationError::Validation(
                        "actionable strategy result missing entry/stop/target".to_string(),
                    ));
                };
                let reasons = if result.reasons.is_empty() {
                    vec![Reason::new("strategy signal")]
                } else {
                    result.reasons.clone()
                };
                (
                    TradeSignal::actionable(
                        signal_id,
                        symbol.clone(),
                        timeframe,
                        side,
                        strategy.name().clone(),
                        strategy.version().clone(),
                        detection.regime,
                        entry,
                        stop,
                        target,
                        result.confidence,
                        reasons,
                        now,
                        self.engine_version.clone(),
                    )?,
                    Some(PriceLevels {
                        entry,
                        stop,
                        target,
                    }),
                )
            }
        };

        let feature_ctx = FeatureContext {
            candles: series.candles(),
            order_book: order_book.as_ref(),
            funding: funding.as_ref(),
            open_interest: open_interest.as_ref(),
            previous_open_interest: None,
            news: news.as_ref(),
            strategy_evaluation: Some((strategy.name().as_str(), &result)),
        };
        let feature_set_id = Id::new(self.identifiers.new_id())?;
        let online_pipeline = OnlineFeaturePipeline {
            symbol: &symbol,
            timeframe,
            schema_version: self.feature_schema_version.clone(),
            regime_detector: self.regime_detector.as_ref(),
            minimum_candles: 1,
        };
        let feature_set = online_pipeline.compute_at(&feature_ctx, feature_set_id, now);

        let decision_id: DecisionId = Id::new(self.identifiers.new_id())?;
        let decision = QuantitativeDecision {
            decision_id,
            signal_id,
            action: signal.action(),
            raw_confidence: result.confidence,
            adjusted_confidence: signal.confidence(),
            model_prediction: None,
            rejection_reason: None,
            proposed_levels,
        };
        let decision_context = DecisionContext {
            feature_set,
            news,
            regime: detection.regime,
        };
        let record = TrainingRecord {
            record_id: Id::generate(),
            symbol: symbol.clone(),
            timeframe,
            strategy_name: strategy.name().clone(),
            strategy_version: strategy.version().clone(),
            observation_timestamp: now,
            decision,
            decision_context,
            outcome: DecisionOutcome::not_executed(),
            label: None,
        };
        // Persisting the decision record must never fail the RPC — a
        // storage hiccup means the signal is still valid and useful to
        // the Trading Core, it just won't have a training record.
        let _ = self.decisions.save(&record).await;

        let event = EventEnvelope::new(
            "SignalEvaluated",
            1,
            signal.id().to_string(),
            "signal",
            1,
            format!("{}-signal-evaluated-1", signal.id()),
            now.value(),
            serde_json::to_value(SignalEvaluated {
                signal_id: signal.id().to_string(),
                symbol: symbol.to_string(),
                timeframe: timeframe.to_string(),
                action: crate::application::mapper::signal_mapper::signal_action_to_str(
                    signal.action(),
                )
                .to_string(),
                strategy: strategy.name().to_string(),
                confidence: signal.confidence().to_string(),
            })
            .unwrap_or(serde_json::Value::Null),
        );
        let _ = self.event_bus.publish(event).await; // best-effort, per docs/decisions

        let data_quality: DataQualityReportDto = quality_report_to_dto(&quality);
        Ok(trade_signal_to_dto(
            &signal,
            self.feature_schema_version.as_str(),
            Vec::new(),
            data_quality,
            &self.engine_version,
        )?)
    }
}
