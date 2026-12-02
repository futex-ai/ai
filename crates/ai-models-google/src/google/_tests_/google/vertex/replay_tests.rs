//! Vertex tool calls preserve native state and use portable foreign parts.

use ai_interface::{ConversationMessage, ErrorKind, FinishReason, Model, ToolDefinition};
use serde_json::json;

use crate::{GoogleModel, vertex};

use super::super::{simple_request, stream_support};
use super::{body, config};

#[tokio::test]
async fn replays_original_calls_and_returns_parallel_results_in_call_order() {
    let native_parts = json!([
        {"text": "Checking", "thought": true},
        {
            "functionCall": {"name": "lookup", "args": {"place": "Paris"}},
            "thoughtSignature": "signed-call"
        },
        {"functionCall": {"name": "lookup", "args": {"place": "London"}}},
        {"functionCall": {"id": "provider-call", "name": "lookup", "args": {"place": "Rome"}}}
    ]);
    let (client, requests) = stream_support::recording_streaming_client(vec![
        vec![
            stream_support::event(json!({
                "candidates": [{"content": {"parts": native_parts}}]
            })),
            stream_support::event(json!({"candidates": [{"finishReason": "STOP"}]})),
        ],
        vec![stream_support::event(json!({
            "candidates": [{
                "content": {"parts": [{"functionCall": {"name": "lookup"}}]},
                "finishReason": "STOP"
            }]
        }))],
        vec![stream_support::event(
            json!({"candidates": [{"finishReason": "STOP"}]}),
        )],
    ]);
    let model = vertex::model_from_config(client, vertex::GEMINI_3_5_FLASH_LITE, config()).unwrap();
    let mut request = simple_request();
    let tool_schema = json!({
        "type": "object",
        "properties": {"place": {"type": "string"}},
        "additionalProperties": false
    });
    request.tools = vec![ToolDefinition {
        name: "lookup".into(),
        description: "Look up the weather.".into(),
        input_schema: tool_schema.clone(),
        activity_verb: None,
    }];

    let first = model.complete(&request).await.unwrap();
    let calls = first.tool_calls();
    assert_eq!(first.finish_reason, FinishReason::ToolCalls);
    assert_eq!(calls.len(), 3);
    assert_ne!(calls[0].id, calls[1].id);
    assert_eq!(calls[0].operation_id.as_deref(), Some(calls[0].id.as_str()));
    assert_eq!(calls[2].id, "provider-call");
    let state = first.parts[1].provider_state().unwrap();
    assert_eq!(state.provider.as_str(), "vertex");
    assert_eq!(state.model, "gemini-3.5-flash-lite");
    assert_eq!(state.payload["parts"], json!([native_parts[1]]));

    request.messages.push(first.to_assistant_message());
    for (call, result) in calls.iter().rev().zip(["Rome", "London", "Paris"]) {
        request
            .messages
            .push(ConversationMessage::tool(result, &call.name, &call.id));
    }
    let second = model.complete(&request).await.unwrap();
    let call = &second.tool_calls()[0];
    assert_eq!(call.input, json!({}));
    request.messages.push(second.to_assistant_message());
    request
        .messages
        .push(ConversationMessage::tool("no args", &call.name, &call.id));
    model.complete(&request).await.unwrap();

    let requests = requests.lock().unwrap();
    assert_eq!(
        body(&requests[0])["tools"][0]["functionDeclarations"][0],
        json!({
            "name": "lookup",
            "description": "Look up the weather.",
            "parametersJsonSchema": tool_schema
        })
    );
    assert_eq!(
        body(&requests[1])["contents"],
        json!([
            {"role":"user","parts":[{"text":"hello"}]},
            {"role":"model","parts":native_parts},
            {"role":"user","parts":[
                {"functionResponse":{"name":"lookup","response":{"result":"Paris"}}},
                {"functionResponse":{"name":"lookup","response":{"result":"London"}}},
                {"functionResponse":{"id":"provider-call","name":"lookup","response":{"result":"Rome"}}}
            ]}
        ])
    );
    assert_eq!(
        &body(&requests[2])["contents"].as_array().unwrap()[3..],
        json!([
            {"role":"model","parts":[{"functionCall":{"name":"lookup"}}]},
            {"role":"user","parts":[{"functionResponse":{"name":"lookup","response":{"result":"no args"}}}]}
        ]).as_array().unwrap()
    );
}

#[tokio::test]
async fn sends_google_history_as_portable_parts_and_returns_vertex_rejection() {
    let (client, requests) = stream_support::recording_streaming_client(vec![
        vec![stream_support::event(json!({
            "candidates": [{
                "content": {"parts": [
                    {"text": "private", "thought": true},
                    {"text": "Checking", "thoughtSignature": "google-text"},
                    {
                        "functionCall": {"id": "google-call", "name": "lookup", "args": {"id": 7}},
                        "thoughtSignature": "google-signature"
                    }
                ]},
                "finishReason": "STOP"
            }]
        }))],
        vec![stream_support::event(json!({
            "error": {"code": 400, "status": "INVALID_ARGUMENT", "message": "missing thought signature"}
        }))],
    ]);
    let google = GoogleModel::new(client.clone(), crate::GEMINI_3_5_FLASH_LITE, "google-demo");
    let vertex =
        vertex::model_from_config(client, vertex::GEMINI_3_5_FLASH_LITE, config()).unwrap();
    let mut request = simple_request();
    let response = google.complete(&request).await.unwrap();
    let call = &response.tool_calls()[0];
    request.messages.push(response.to_assistant_message());
    request
        .messages
        .push(ConversationMessage::tool("Seven", &call.name, &call.id));

    let error = vertex.complete(&request).await.unwrap_err();

    let requests = requests.lock().unwrap();
    assert_eq!(
        body(&requests[1])["contents"],
        json!([
            {"role":"user","parts":[{"text":"hello"}]},
            {"role":"model","parts":[
                {"text":"Checking"},
                {"functionCall":{"name":"lookup","args":{"id":7}}}
            ]},
            {"role":"user","parts":[
                {"functionResponse":{"name":"lookup","response":{"result":"Seven"}}}
            ]}
        ])
    );
    assert_eq!(error.core().kind, ErrorKind::InvalidRequest);
    assert_eq!(error.core().provider, "vertex");
    assert_eq!(error.core().message, "HTTP 400: missing thought signature");
}
