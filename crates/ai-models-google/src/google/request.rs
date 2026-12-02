//! Google Gemini request and continuation mapping.

use ai_interface::{ModelRequest, ModelResult, ToolDefinition};
use ai_models_core::{ErrorContext, ResolvedModelControls};

use super::{
    api::GeminiApi,
    contents::{google_contents, text_part},
    request_types::{
        GoogleFunctionDeclaration, GoogleGenerationConfig, GoogleInstruction, GoogleRequest,
        GoogleToolGroup, VertexTextResponseFormat,
    },
    thinking::thinking_config,
    tool_config::tool_config,
};

pub(super) fn build_request(
    context: &ErrorContext,
    api: GeminiApi,
    model_id: &str,
    request: &ModelRequest,
    controls: &ResolvedModelControls,
) -> ModelResult<GoogleRequest> {
    if let Err(error) = request.validate_messages(api.provider_id().as_str(), model_id) {
        return Err(context.apply_model_error(error));
    }
    Ok(GoogleRequest {
        system_instruction: request
            .nonblank_system_prompt()
            .map(|text| GoogleInstruction {
                parts: vec![text_part(text)],
            }),
        contents: google_contents(context, api, &request.messages)?,
        tools: if request.tools.is_empty() {
            Vec::new()
        } else {
            vec![GoogleToolGroup {
                function_declarations: request.tools.iter().map(tool).collect(),
            }]
        },
        generation_config: generation_config(api, model_id, request, controls)?,
        tool_config: tool_config(controls.tool_choice.as_ref()),
    })
}

fn generation_config(
    api: GeminiApi,
    model_id: &str,
    request: &ModelRequest,
    controls: &ResolvedModelControls,
) -> ModelResult<Option<GoogleGenerationConfig>> {
    let response_schema = request
        .response_schema
        .as_ref()
        .map(|response_schema| response_schema.schema.clone());
    let thinking_config = thinking_config(api, model_id, controls.effort)?;
    if response_schema.is_none()
        && thinking_config.is_none()
        && controls.temperature.is_none()
        && controls.top_p.is_none()
        && controls.max_output_tokens.is_none()
        && controls.stop_sequences.is_empty()
    {
        return Ok(None);
    }
    let (response_json_schema, response_format) = match api {
        GeminiApi::Developer => (response_schema, None),
        GeminiApi::Vertex => (
            None,
            response_schema.map(|schema| [VertexTextResponseFormat::json(schema)]),
        ),
    };
    Ok(Some(GoogleGenerationConfig {
        response_mime_type: response_json_schema.as_ref().map(|_| "application/json"),
        response_json_schema,
        response_format,
        thinking_config,
        temperature: controls.temperature,
        top_p: controls.top_p,
        max_output_tokens: controls.max_output_tokens,
        stop_sequences: controls.stop_sequences.clone(),
    }))
}

fn tool(tool: &ToolDefinition) -> GoogleFunctionDeclaration {
    GoogleFunctionDeclaration {
        name: tool.name.clone(),
        description: tool.description.clone(),
        parameters_json_schema: tool.input_schema.clone(),
    }
}
