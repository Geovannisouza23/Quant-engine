use crate::application::dto::{CalculateFeaturesResponseDto, FeatureSchemaEntryDto};
use crate::domain::feature::{FeatureDataType, FeatureSchemaSet, FeatureSet, FeatureSource};

use super::market_mapper::quality_report_to_dto;
use super::signal_mapper::feature_entry_to_dto;

pub fn feature_set_to_calculate_response_dto(
    feature_set: &FeatureSet,
) -> CalculateFeaturesResponseDto {
    CalculateFeaturesResponseDto {
        feature_set_id: feature_set.feature_set_id.to_string(),
        schema_version: feature_set.schema_version.to_string(),
        features: feature_set
            .features
            .iter()
            .map(feature_entry_to_dto)
            .collect(),
        quality: quality_report_to_dto(&feature_set.quality),
        deterministic_hash: feature_set.deterministic_hash(),
        calculated_at: feature_set.calculation_timestamp.value(),
    }
}

fn data_type_to_str(data_type: FeatureDataType) -> &'static str {
    match data_type {
        FeatureDataType::Numeric => "numeric",
        FeatureDataType::Categorical => "categorical",
        FeatureDataType::Bool => "bool",
    }
}

fn source_to_str(source: FeatureSource) -> &'static str {
    match source {
        FeatureSource::Indicator => "indicator",
        FeatureSource::MarketMicrostructure => "market_microstructure",
        FeatureSource::Derivatives => "derivatives",
        FeatureSource::Regime => "regime",
        FeatureSource::News => "news",
        FeatureSource::Calendar => "calendar",
        FeatureSource::Strategy => "strategy",
    }
}

pub fn feature_schema_set_to_dto(schema_set: &FeatureSchemaSet) -> Vec<FeatureSchemaEntryDto> {
    schema_set
        .schemas
        .iter()
        .map(|s| FeatureSchemaEntryDto {
            name: s.name.to_string(),
            data_type: data_type_to_str(s.data_type).to_string(),
            description: s.description.to_string(),
            nullable: s.nullable,
            source: source_to_str(s.source).to_string(),
        })
        .collect()
}
