//! Google model specs and provider-owned custom defaults.

use std::borrow::Cow;

use ai_interface::{
    CostTier, CustomModelDefaults, Effort, ForcedToolChoice, IntelligenceScore, ModelFeature,
    ModelSpec, ProviderId, RoutingTiers, Sampling, SpeedTier,
};

use crate::effort_mapping::{EffortProfile, FLASH_ID, FLASH_LITE_ID, IMAGE_ID, supported_efforts};

/// Stable identity of the Google provider.
pub const PROVIDER_ID: ProviderId = ProviderId::new("google");

/// Controls used by an unlisted Google model unless the caller replaces them.
pub const CUSTOM_DEFAULTS: CustomModelDefaults = CustomModelDefaults {
    context_window_tokens: 0,
    max_output_tokens: u32::MAX,
    efforts: supported_efforts(EffortProfile::Budget),
    default_effort: None,
    forced_tool_choice: ForcedToolChoice::Always,
    sampling: Sampling::Adjustable,
    supports_stop_sequences: true,
    supports_deferred: false,
    requires_output_limit: false,
    replay_efforts: &Effort::ALL,
};

/// Previous-generation flagship provider id for existing-account access.
pub const GEMINI_2_5_PRO: &str = "gemini-2.5-pro";

/// Previous-generation balanced provider id for existing-account access.
pub const GEMINI_2_5_FLASH: &str = "gemini-2.5-flash";

/// Previous-generation low-latency provider id for existing-account access.
pub const GEMINI_2_5_FLASH_LITE: &str = "gemini-2.5-flash-lite";

const GEMINI_FEATURES: &[ModelFeature] = &[
    ModelFeature::ToolCalling,
    ModelFeature::StructuredOutput,
    ModelFeature::Vision,
    ModelFeature::VideoInput,
    ModelFeature::LongContext,
    ModelFeature::Reasoning,
];
const IMAGE_FEATURES: &[ModelFeature] = &[ModelFeature::ImageGeneration, ModelFeature::Vision];

/// Balanced Gemini model with low, medium, and high thinking.
pub const GEMINI_3_6_FLASH: ModelSpec = ModelSpec {
    provider: PROVIDER_ID,
    provider_model_id: Cow::Borrowed(FLASH_ID),
    context_window_tokens: 1_048_576,
    max_output_tokens: 65_536,
    efforts: supported_efforts(EffortProfile::Flash),
    default_effort: Some(Effort::Medium),
    forced_tool_choice: ForcedToolChoice::Always,
    sampling: Sampling::Adjustable,
    supports_stop_sequences: true,
    supports_deferred: false,
    requires_output_limit: false,
    replay_efforts: Cow::Borrowed(&Effort::ALL),
    features: Cow::Borrowed(GEMINI_FEATURES),
    routing: Some(RoutingTiers {
        intelligence: IntelligenceScore::Nine,
        speed: SpeedTier::Fast,
        cost: CostTier::Medium,
    }),
};

/// Low-latency Gemini model whose default low effort uses native minimal thinking.
pub const GEMINI_3_5_FLASH_LITE: ModelSpec = flash_lite_spec(PROVIDER_ID);

/// Gemini image generation model.
pub const GEMINI_3_1_FLASH_IMAGE: ModelSpec = flash_image_spec(PROVIDER_ID);

/// One spec for each known Google provider model.
pub const CATALOG: &[ModelSpec] = &[
    GEMINI_3_6_FLASH,
    GEMINI_3_5_FLASH_LITE,
    GEMINI_3_1_FLASH_IMAGE,
];

/// Returns Google models known to this provider crate.
pub fn known_models() -> Vec<ModelSpec> {
    CATALOG.to_vec()
}

pub(crate) const fn flash_lite_spec(provider: ProviderId) -> ModelSpec {
    ModelSpec {
        provider,
        provider_model_id: Cow::Borrowed(FLASH_LITE_ID),
        context_window_tokens: 1_048_576,
        max_output_tokens: 65_536,
        efforts: supported_efforts(EffortProfile::FlashLite),
        default_effort: Some(Effort::Low),
        forced_tool_choice: ForcedToolChoice::Always,
        sampling: Sampling::Adjustable,
        supports_stop_sequences: true,
        supports_deferred: false,
        requires_output_limit: false,
        replay_efforts: Cow::Borrowed(&Effort::ALL),
        features: Cow::Borrowed(GEMINI_FEATURES),
        routing: Some(RoutingTiers {
            intelligence: IntelligenceScore::Seven,
            speed: SpeedTier::VeryFast,
            cost: CostTier::Low,
        }),
    }
}

pub(crate) const fn flash_image_spec(provider: ProviderId) -> ModelSpec {
    ModelSpec {
        provider,
        provider_model_id: Cow::Borrowed(IMAGE_ID),
        context_window_tokens: 131_072,
        max_output_tokens: 0,
        efforts: supported_efforts(EffortProfile::Image),
        default_effort: None,
        forced_tool_choice: ForcedToolChoice::Always,
        sampling: Sampling::Adjustable,
        supports_stop_sequences: true,
        supports_deferred: false,
        requires_output_limit: false,
        replay_efforts: Cow::Borrowed(&[]),
        features: Cow::Borrowed(IMAGE_FEATURES),
        routing: Some(RoutingTiers {
            intelligence: IntelligenceScore::Nine,
            speed: SpeedTier::Fast,
            cost: CostTier::Medium,
        }),
    }
}

#[cfg(test)]
#[path = "_tests_/catalog_tests.rs"]
mod catalog_tests;
