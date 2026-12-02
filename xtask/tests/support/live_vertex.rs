//! Shared Vertex AI settings for the live chat and image probes.

use std::{env, sync::Arc};

use ai_models_google::vertex::provider_config;
use ai_models_registry::ProviderConfig;
use json_http::StaticHeaderAuth;

/// Reads the project, location, and token from the dedicated Vertex variables.
pub(super) fn live_config() -> ProviderConfig {
    build_config(
        &required_env("LIVE_VERTEX_PROJECT"),
        &required_env("LIVE_VERTEX_LOCATION"),
        required_env("LIVE_VERTEX_ACCESS_TOKEN"),
    )
}

/// Builds a valid publisher route for credential-free registry construction.
pub(super) fn placeholder_config() -> ProviderConfig {
    build_config(
        "placeholder-project",
        "global",
        "credential-free-construction-token".to_owned(),
    )
}

fn build_config(project: &str, location: &str, token: String) -> ProviderConfig {
    let auth = Arc::new(StaticHeaderAuth::bearer_token(token));
    provider_config(project, location, auth).expect("valid Vertex AI project and location")
}

fn required_env(name: &str) -> String {
    let value = env::var(name).unwrap_or_else(|_| panic!("{name} must be set"));
    assert!(!value.trim().is_empty(), "{name} must not be empty");
    value
}
