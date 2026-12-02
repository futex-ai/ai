//! Private typed Gemini parts and versioned continuation payloads.

use ai_interface::{ErrorKind, ModelResult, ProviderId, ProviderState};
use ai_models_core::ErrorContext;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::api::GeminiApi;

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct GoogleAssistantPart {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) thought: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) function_call: Option<GoogleFunctionCallContext>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) thought_signature: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(super) struct GoogleFunctionCallContext {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) id: Option<String>,
    pub(super) name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) args: Option<Value>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(super) struct GooglePartState {
    #[serde(default)]
    pub(super) scope: GoogleStateScope,
    pub(super) parts: Vec<GoogleAssistantPart>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) unsigned_call: Option<GoogleFunctionCallContext>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum GoogleStateScope {
    #[default]
    Message,
    Part,
    NormalizedText,
}

impl GooglePartState {
    pub(super) fn new(parts: Vec<GoogleAssistantPart>) -> Self {
        Self {
            scope: GoogleStateScope::Part,
            parts,
            unsigned_call: None,
        }
    }

    pub(super) fn has_signature(&self) -> bool {
        self.parts
            .iter()
            .any(|part| part.thought_signature.is_some())
    }

    pub(super) fn encode(
        &self,
        provider: ProviderId,
        model: &str,
    ) -> Result<ProviderState, serde_json::Error> {
        let value = serde_json::to_value(self)?;
        Ok(ProviderState {
            provider,
            model: model.to_owned(),
            version: 1,
            payload: match value {
                Value::Object(payload) => payload,
                _ => Default::default(),
            },
        })
    }

    pub(super) fn decode(
        state: &ProviderState,
        context: &ErrorContext,
        api: GeminiApi,
    ) -> ModelResult<Option<Self>> {
        if state.provider != api.provider_id() {
            return Ok(None);
        }
        let provider = match api {
            GeminiApi::Developer => "Google",
            GeminiApi::Vertex => "Vertex",
        };
        if state.version != 1 {
            return Err(context.model_error(
                ErrorKind::InvalidRequest,
                format!(
                    "{provider} provider state has unsupported version {}",
                    state.version
                ),
            ));
        }
        match serde_json::from_value(Value::Object(state.payload.clone())) {
            Ok(payload) => Ok(Some(payload)),
            Err(_) => Err(context.model_error(
                ErrorKind::InvalidRequest,
                format!("{provider} provider state has an invalid payload"),
            )),
        }
    }
}
