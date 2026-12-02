//! Google-published Gemini models on standard Vertex AI project endpoints.

mod config;

use ai_interface::{CustomModelDefaults, ModelSpec, ProviderId};

use crate::catalog::{flash_image_spec, flash_lite_spec};

pub(crate) use config::is_http_endpoint;
pub use config::{VertexConfigError, image_from_config, model_from_config, provider_config};

/// Stable identity of the Vertex AI provider.
pub const PROVIDER_ID: ProviderId = ProviderId::new("vertex");

/// Controls used by an unlisted Vertex AI model unless the caller replaces them.
pub const CUSTOM_DEFAULTS: CustomModelDefaults = crate::CUSTOM_DEFAULTS;

/// Low-latency Vertex AI Gemini model with tool and structured output support.
pub const GEMINI_3_5_FLASH_LITE: ModelSpec = flash_lite_spec(PROVIDER_ID);

/// Gemini image generation and editing on Vertex AI.
pub const GEMINI_3_1_FLASH_IMAGE: ModelSpec = flash_image_spec(PROVIDER_ID);

/// Models listed by the Vertex AI provider.
pub const CATALOG: &[ModelSpec] = &[GEMINI_3_5_FLASH_LITE, GEMINI_3_1_FLASH_IMAGE];

#[cfg(test)]
#[path = "_tests_/config_tests.rs"]
mod config_tests;
