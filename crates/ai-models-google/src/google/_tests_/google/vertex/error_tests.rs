//! Vertex stream identity, moderation, and failure handling.

use ai_interface::{ErrorKind, FinishReason, Model};
use serde_json::json;

use crate::vertex::{GEMINI_3_5_FLASH_LITE, model_from_config};

use super::super::{simple_request, stream_support};
use super::{ACCESS_TOKEN, config};

#[tokio::test]
async fn classifies_initial_provider_errors_with_redacted_vertex_identity() {
    let cases = [
        (403, "PERMISSION_DENIED", ErrorKind::RejectedKey),
        (429, "RESOURCE_EXHAUSTED", ErrorKind::RateLimited),
        (404, "NOT_FOUND", ErrorKind::UnknownModel),
    ];
    let (client, requests) = stream_support::recording_streaming_client(
        cases
            .iter()
            .map(|(code, status, _)| {
                vec![stream_support::event(json!({
                    "error": {"code":code, "status":status, "message":format!("rejected {ACCESS_TOKEN}")}
                }))]
            })
            .collect(),
    );
    let model = model_from_config(client, GEMINI_3_5_FLASH_LITE, config()).unwrap();

    for (code, _, kind) in cases {
        let error = model.complete(&simple_request()).await.unwrap_err();
        assert_eq!(error.core().kind, kind);
        assert_eq!(error.core().provider, "vertex");
        assert_eq!(error.core().model_id, "gemini-3.5-flash-lite");
        assert_eq!(
            error.core().message,
            format!("HTTP {code}: rejected [redacted]")
        );
        assert!(!format!("{error:?}").contains(ACCESS_TOKEN));
    }
    assert_eq!(requests.lock().unwrap().len(), 3);
}

#[tokio::test]
async fn interrupts_after_progress_without_resubmitting() {
    let (client, requests) = stream_support::recording_streaming_client(vec![vec![
        stream_support::event(json!({
            "candidates": [{"content": {"parts": [{"text": "partial answer"}]}}]
        })),
        Err(json_http::Error::transport("stream closed")),
    ]]);
    let model = model_from_config(client, GEMINI_3_5_FLASH_LITE, config()).unwrap();

    let error = model.complete(&simple_request()).await.unwrap_err();

    assert_eq!(error.core().provider, "vertex");
    assert_eq!(error.core().kind, ErrorKind::Interrupted);
    assert_eq!(requests.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn maps_model_armor_to_filtered_finish() {
    let (client, _) =
        stream_support::recording_streaming_client(vec![vec![stream_support::event(json!({
            "candidates": [{"finishReason": "MODEL_ARMOR"}]
        }))]]);
    let model = model_from_config(client, GEMINI_3_5_FLASH_LITE, config()).unwrap();

    let response = model.complete(&simple_request()).await.unwrap();

    assert_eq!(response.finish_reason, FinishReason::Filtered);
    assert_eq!(response.provider, "vertex");
}
