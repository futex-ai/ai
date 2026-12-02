//! Vertex route requirements and registry credential isolation.

#[cfg(feature = "google")]
use std::sync::Arc;

#[cfg(feature = "google")]
use ai_interface::{ConversationMessage, ModelRequest};
#[cfg(feature = "google")]
use ai_models_core::test_support::{SseFixture, event, recording_streaming_client};
use ai_models_google::vertex;
#[cfg(feature = "google")]
use json_http::StaticHeaderAuth;
#[cfg(feature = "google")]
use serde_json::json;

use crate::{BuildError, ProviderConfig, Registry};

use super::support::unused_http;

#[test]
fn vertex_model_and_image_require_an_explicit_base_url() {
    let registry = Registry::new(unused_http())
        .with_provider(ProviderConfig::new(vertex::PROVIDER_ID, "vertex-token"));
    let missing = Some(BuildError::MissingBaseUrl {
        provider: vertex::PROVIDER_ID,
    });

    assert_eq!(
        registry.model(&vertex::GEMINI_3_5_FLASH_LITE).err(),
        missing
    );
    assert_eq!(
        registry.image(&vertex::GEMINI_3_1_FLASH_IMAGE).err(),
        missing
    );
}

#[cfg(feature = "google")]
#[tokio::test]
async fn google_and_vertex_share_a_registry_with_separate_routes_and_credentials() {
    let reply = || {
        SseFixture::Stream(vec![event(json!({
            "candidates":[{"finishReason":"STOP","content":{"parts":[{"text":"Done"}]}}]
        }))])
    };
    let (http, requests) = recording_streaming_client(vec![reply(), reply()]);
    let vertex_config = vertex::provider_config(
        "test-project",
        "global",
        Arc::new(StaticHeaderAuth::bearer_token("vertex-token")),
    )
    .unwrap();
    let registry = Registry::new(http)
        .with_provider(ProviderConfig::new(
            ai_models_google::PROVIDER_ID,
            "google-key",
        ))
        .with_provider(vertex_config);
    let request = ModelRequest {
        system_prompt: String::new(),
        messages: vec![ConversationMessage::user("Say done")],
        tools: Vec::new(),
        response_schema: None,
        controls: Default::default(),
    };

    let google_result = registry
        .model(&ai_models_google::GEMINI_3_5_FLASH_LITE)
        .unwrap()
        .complete(&request)
        .await
        .unwrap();
    let vertex_result = registry
        .model(&vertex::GEMINI_3_5_FLASH_LITE)
        .unwrap()
        .complete(&request)
        .await
        .unwrap();

    assert_eq!(google_result.provider, "google");
    assert_eq!(vertex_result.provider, "vertex");
    assert_eq!(google_result.model_id, vertex_result.model_id);
    let sent = requests.lock().unwrap();
    assert_eq!(sent.len(), 2);
    assert_eq!(
        sent[0].url,
        "https://generativelanguage.googleapis.com/v1beta/models/gemini-3.5-flash-lite:streamGenerateContent?alt=sse"
    );
    assert_eq!(
        sent[1].url,
        "https://aiplatform.googleapis.com/v1/projects/test-project/locations/global/publishers/google/models/gemini-3.5-flash-lite:streamGenerateContent?alt=sse"
    );
    assert_eq!(
        sent[0].headers.get("x-goog-api-key").map(String::as_str),
        Some("google-key")
    );
    assert_eq!(sent[0].headers.get("Authorization"), None);
    assert_eq!(
        sent[1].headers.get("Authorization").map(String::as_str),
        Some("Bearer vertex-token")
    );
    assert_eq!(sent[1].headers.get("x-goog-api-key"), None);
}
