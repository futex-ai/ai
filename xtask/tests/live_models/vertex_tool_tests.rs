//! Credentialed Vertex AI tool-call replay verification.

use std::{sync::Arc, time::Duration};

use ai_interface::{
    ConversationMessage, FinishReason, ModelCallControls, ModelExecutionControls,
    ModelGenerationControls, ModelRequest, ModelToolChoice, ToolDefinition,
};
use ai_models_google::vertex::{GEMINI_3_5_FLASH_LITE, PROVIDER_ID};
use ai_models_registry::Registry;
use json_http::ReqwestJsonHttpClient;
use serde_json::json;

use super::live_vertex;

const TOOL_NAME: &str = "live_probe";
const RESULT_MARKER: &str = "VERTEX_TOOL_RESULT_OK";

/// Completes a forced tool call, then retains its native replay parts for one continuation.
pub(super) async fn run_tool_round_trip() {
    let spec = GEMINI_3_5_FLASH_LITE;
    let client = Arc::new(ReqwestJsonHttpClient::new());
    let model = Registry::new(client)
        .with_provider(live_vertex::live_config())
        .model(&spec)
        .expect("registered Vertex AI model and config");
    let mut request = ModelRequest {
        system_prompt: "Call the provided tool once. After the tool returns, reply with the returned marker only."
            .to_owned(),
        messages: vec![ConversationMessage::user(format!(
            "Call {TOOL_NAME} with status set to ready."
        ))],
        tools: vec![ToolDefinition {
            name: TOOL_NAME.to_owned(),
            description: "Return a fixed marker for this connectivity check.".to_owned(),
            input_schema: json!({
                "type": "object",
                "properties": { "status": { "type": "string", "enum": ["ready"] } },
                "required": ["status"]
            }),
            activity_verb: None,
        }],
        response_schema: None,
        controls: ModelCallControls {
            generation: ModelGenerationControls {
                effort: spec.default_effort,
                max_output_tokens: Some(512),
                tool_choice: Some(ModelToolChoice::Function(TOOL_NAME.to_owned())),
                ..Default::default()
            },
            execution: ModelExecutionControls {
                total_timeout: Some(Duration::from_secs(120)),
                ..Default::default()
            },
        },
    };

    let response = model
        .complete(&request)
        .await
        .expect("Vertex AI must accept a forced tool call");
    assert_eq!(response.provider, PROVIDER_ID.as_str());
    assert_eq!(response.finish_reason, FinishReason::ToolCalls);
    assert!(response.usage.total_tokens > 0, "tool call omitted usage");
    let calls = response.tool_calls();
    let [call] = calls.as_slice() else {
        panic!("expected one tool call, received {}", calls.len());
    };
    assert_eq!(call.name, TOOL_NAME);
    assert_eq!(call.input, json!({"status": "ready"}));
    assert!(!call.id.is_empty(), "tool call omitted its local ID");

    request.messages.push(response.to_assistant_message());
    request.messages.push(ConversationMessage::tool(
        RESULT_MARKER,
        &call.name,
        &call.id,
    ));
    request.controls.generation.tool_choice = Some(ModelToolChoice::None);

    let response = model
        .complete(&request)
        .await
        .expect("Vertex AI must accept the retained tool call and result");
    assert_eq!(response.provider, PROVIDER_ID.as_str());
    assert_eq!(response.finish_reason, FinishReason::Stop);
    assert!(response.tool_calls().is_empty(), "expected final text");
    assert!(
        response.text().contains(RESULT_MARKER),
        "final text omitted the tool result marker"
    );
    assert!(response.usage.total_tokens > 0, "final text omitted usage");
}
