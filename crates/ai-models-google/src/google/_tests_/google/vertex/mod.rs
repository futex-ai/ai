//! Vertex chat contract tests using the shared mock streaming transport.

mod error_tests;
mod replay_tests;
mod request_tests;

use std::sync::Arc;

use ai_models_core::ProviderConfig;
use json_http::{JsonHttpRequest, StaticHeaderAuth};
use serde_json::Value;

use crate::vertex::provider_config;

const ACCESS_TOKEN: &str = "vertex-fixture-token";

fn config() -> ProviderConfig {
    provider_config(
        "cloud-project",
        "global",
        Arc::new(StaticHeaderAuth::bearer_token(ACCESS_TOKEN)),
    )
    .unwrap()
}

fn body(request: &JsonHttpRequest) -> Value {
    serde_json::from_slice(request.body.as_ref().unwrap().as_json_bytes().unwrap()).unwrap()
}
