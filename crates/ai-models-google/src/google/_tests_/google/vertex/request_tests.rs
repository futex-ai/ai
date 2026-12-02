//! Vertex routes, call controls, media input, and structured output.

use std::{collections::BTreeMap, sync::Arc, time::Duration};

use ai_interface::{ConversationMessage, ConversationPart, Effort, Model, StructuredOutputSchema};
use json_http::{JsonHttpAuthMock, JsonHttpMethod};
use serde_json::json;
use unimock::{MockFn, Unimock, matching};

use crate::vertex::{GEMINI_3_5_FLASH_LITE, model_from_config, provider_config};

use super::super::{simple_request, stream_support};
use super::body;

#[tokio::test]
async fn posts_to_publisher_prefix_with_fresh_bearer_auth_and_configured_deadlines() {
    let auth = Arc::new(Unimock::new(JsonHttpAuthMock::apply_headers.stub(
        |calls| {
            calls
                .call(matching!(_))
                .answers(&|_, headers: &mut BTreeMap<String, String>| {
                    headers.insert("Authorization".into(), "Bearer initial-token".into());
                    Ok(())
                })
                .once()
                .then()
                .answers(&|_, headers: &mut BTreeMap<String, String>| {
                    headers.insert("Authorization".into(), "Bearer refreshed-token".into());
                    Ok(())
                })
                .once();
        },
    )));
    let chunk = json!({"candidates": [{"finishReason": "STOP"}]});
    let (client, requests) = stream_support::recording_streaming_client(vec![
        vec![stream_support::event(chunk.clone())],
        vec![stream_support::event(chunk)],
    ]);
    let config = provider_config("cloud-project", "us", auth)
        .unwrap()
        .with_header("authorization", "Bearer default-token")
        .with_header("x-route", "vertex")
        .with_total_timeout(Duration::from_secs(75))
        .with_idle_timeout(Duration::from_secs(20));
    let model = model_from_config(client, GEMINI_3_5_FLASH_LITE, config).unwrap();
    let mut request = simple_request();

    model.complete(&request).await.unwrap();
    request.controls.execution.total_timeout = Some(Duration::from_secs(45));
    model.complete(&request).await.unwrap();

    let requests = requests.lock().unwrap();
    assert_eq!(requests.len(), 2);
    for (request, authorization, timeout) in [
        (&requests[0], "Bearer initial-token", 75),
        (&requests[1], "Bearer refreshed-token", 45),
    ] {
        assert_eq!(request.method, JsonHttpMethod::Post);
        assert!(!request.follow_redirects);
        assert_eq!(
            request.url,
            "https://aiplatform.us.rep.googleapis.com/v1/projects/cloud-project/locations/us/publishers/google/models/gemini-3.5-flash-lite:streamGenerateContent?alt=sse"
        );
        assert_eq!(
            request.headers.get("Authorization").map(String::as_str),
            Some(authorization)
        );
        assert_eq!(
            request.headers.get("x-route").map(String::as_str),
            Some("vertex")
        );
        assert!(request.auth_headers.contains("authorization"));
        assert_eq!(request.timeout, Duration::from_secs(timeout));
        assert_eq!(request.idle_timeout, Some(Duration::from_secs(20)));
        assert_eq!(
            body(request)["generationConfig"]["thinkingConfig"]["thinkingLevel"],
            "MINIMAL"
        );
    }
}

#[tokio::test]
async fn sends_native_structured_output_schema_and_inline_media_through_a_proxy() {
    let (client, requests) =
        stream_support::recording_streaming_client(vec![vec![stream_support::event(json!({
            "candidates": [{
                "finishReason": "STOP",
                "content": {"parts": [{"text": "{\"count\":2}"}]}
            }]
        }))]]);
    let config = super::config().with_base_url("https://proxy.example/vertex/publisher/");
    let model = model_from_config(client, GEMINI_3_5_FLASH_LITE, config).unwrap();
    let schema = json!({
        "type": "object",
        "properties": {"count": {"type": "integer"}},
        "required": ["count"],
        "additionalProperties": false
    });
    let mut request = simple_request();
    request.messages = vec![ConversationMessage::user_with_parts(vec![
        ConversationPart::text("Count the objects."),
        ConversationPart::image("image/png", "AQI="),
        ConversationPart::video("video/mp4", "AwQ="),
    ])];
    request.response_schema = Some(StructuredOutputSchema {
        name: "count".into(),
        schema: schema.clone(),
    });

    let response = model.complete(&request).await.unwrap();

    let requests = requests.lock().unwrap();
    assert_eq!(
        requests[0].url,
        "https://proxy.example/vertex/publisher/models/gemini-3.5-flash-lite:streamGenerateContent?alt=sse"
    );
    let body = body(&requests[0]);
    assert_eq!(
        body["contents"][0]["parts"],
        json!([
            {"text": "Count the objects."},
            {"inlineData": {"mimeType": "image/png", "data": "AQI="}},
            {"inlineData": {"mimeType": "video/mp4", "data": "AwQ="}}
        ])
    );
    assert_eq!(
        body["generationConfig"],
        json!({
            "thinkingConfig": {"thinkingLevel": "MINIMAL"},
            "responseFormat": [{"text": {"mimeType": "APPLICATION_JSON", "schema": schema}}]
        })
    );
    assert_eq!(response.structured_output, Some(json!({"count": 2})));
    assert_eq!(response.provider, "vertex");
    assert_eq!(
        response.catalog_model_id.as_deref(),
        Some("vertex/gemini-3.5-flash-lite")
    );
    assert_eq!(response.thinking_level, Some(Effort::Low));
}
