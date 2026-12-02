//! Vertex image settings, edit wire format, and typed moderation.

use std::sync::Arc;

use ai_interface::{
    ErrorKind, GeneratedImage, ImageGenerationAspect, ImageGenerationError,
    ImageGenerationInputImage, ImageGenerationQuality, ImageGenerationRequest, ImageGenerator,
};
use ai_models_core::ProviderConfig;
use json_http::{JsonHttpResponse, JsonHttpTransportMock, TransportBackedJsonHttpClient};
use serde_json::{Value, json};
use unimock::{MockFn, Unimock, matching};

use crate::vertex::{GEMINI_3_1_FLASH_IMAGE, PROVIDER_ID, image_from_config};

use super::client_tests::recording_http_client;

const TOKEN: &str = "vertex-image-token";

#[tokio::test]
async fn edits_an_image_with_vertex_bearer_auth_and_aspect_format() {
    let (client, requests) = recording_http_client();
    let generator = image_from_config(client, GEMINI_3_1_FLASH_IMAGE, config()).unwrap();

    let response = generator
        .generate(&ImageGenerationRequest {
            prompt: "Make the circle green.".into(),
            aspect: ImageGenerationAspect::Landscape,
            quality: ImageGenerationQuality::High,
            input_images: vec![ImageGenerationInputImage {
                mime_type: "image/png".into(),
                data: vec![2, 3],
            }],
        })
        .await
        .unwrap();

    let requests = requests.lock().unwrap();
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert!(!request.follow_redirects);
    assert_eq!(
        request.url,
        "https://proxy.example/vertex/publisher/models/gemini-3.1-flash-image:generateContent"
    );
    assert_eq!(
        request.headers.get("Authorization").map(String::as_str),
        Some("Bearer vertex-image-token")
    );
    let body: Value =
        serde_json::from_slice(request.body.as_ref().unwrap().as_json_bytes().unwrap()).unwrap();
    assert_eq!(
        body,
        json!({
            "contents": [{
                "role": "user",
                "parts": [
                    {"text": "Make the circle green."},
                    {"inlineData": {"mimeType": "image/png", "data": "AgM="}}
                ]
            }],
            "generationConfig": {
                "responseModalities": ["IMAGE"],
                "responseFormat": [{"image": {"aspectRatio": "ASPECT_RATIO_THREE_BY_TWO"}}]
            }
        })
    );
    assert_eq!(response.provider, "vertex");
    assert_eq!(response.model_id, "gemini-3.1-flash-image");
    assert_eq!(
        response.image,
        GeneratedImage {
            mime_type: "image/png".into(),
            data: vec![1],
        }
    );
}

#[tokio::test]
async fn classifies_vertex_moderation_and_missing_image_results() {
    let cases = [
        (
            "candidate MODEL_ARMOR",
            json!({"candidates":[{
                "finishReason":"MODEL_ARMOR",
                "finishMessage":format!("blocked {TOKEN}")
            }]}),
            ErrorKind::ContentPolicy,
            "blocked [redacted]",
            false,
        ),
        (
            "prompt MODEL_ARMOR",
            json!({"promptFeedback":{
                "blockReason":"MODEL_ARMOR",
                "blockReasonMessage":format!("blocked {TOKEN}")
            }}),
            ErrorKind::ContentPolicy,
            "blocked [redacted]",
            false,
        ),
        (
            "prompt JAILBREAK",
            json!({"promptFeedback":{
                "blockReason":"JAILBREAK",
                "blockReasonMessage":format!("blocked {TOKEN}")
            }}),
            ErrorKind::ContentPolicy,
            "blocked [redacted]",
            false,
        ),
        (
            "missing image",
            json!({"candidates":[{"finishReason":"STOP","content":{"parts":[
                {"text":"Sorry, no image."}
            ]}}]}),
            ErrorKind::InvalidOutput,
            "no image returned",
            true,
        ),
    ];
    for (case, body, kind, message, no_image) in cases {
        let transport = Arc::new(Unimock::new(
            JsonHttpTransportMock::execute
                .some_call(matching!(_))
                .returns(Ok(JsonHttpResponse {
                    headers: Default::default(),
                    status: 200,
                    body,
                })),
        ));
        let generator = image_from_config(
            Arc::new(TransportBackedJsonHttpClient::new(transport)),
            GEMINI_3_1_FLASH_IMAGE,
            config(),
        )
        .unwrap();

        let error = generator
            .generate(&ImageGenerationRequest {
                prompt: "Draw a triangle.".into(),
                ..Default::default()
            })
            .await
            .unwrap_err();

        assert_eq!(error.core().kind, kind, "{case}");
        assert_eq!(error.core().provider, "vertex");
        assert_eq!(error.core().model_id, "gemini-3.1-flash-image");
        assert_eq!(error.core().message, message);
        assert_eq!(
            matches!(error, ImageGenerationError::NoImage { .. }),
            no_image
        );
    }
}

fn config() -> ProviderConfig {
    ProviderConfig::new(PROVIDER_ID, TOKEN).with_base_url("https://proxy.example/vertex/publisher")
}
