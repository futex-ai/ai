//! Route, credential, and identity differences between the two Gemini APIs.

use ai_interface::ProviderId;
use ai_models_core::{ApiKeyScheme, ProviderConfig};
use json_http::{JsonHttpClient, JsonHttpRequestBuilder};

use crate::{PROVIDER_ID, vertex};

use super::GOOGLE_API_BASE_URL;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum GeminiApi {
    #[default]
    Developer,
    Vertex,
}

#[derive(Clone, Copy)]
pub(super) enum GeminiCall {
    Stream,
    Image,
}

impl GeminiApi {
    pub(super) fn provider_id(self) -> ProviderId {
        match self {
            Self::Developer => PROVIDER_ID,
            Self::Vertex => vertex::PROVIDER_ID,
        }
    }

    pub(super) fn auth_scheme(self) -> ApiKeyScheme {
        match self {
            Self::Developer => ApiKeyScheme::Header("x-goog-api-key"),
            Self::Vertex => ApiKeyScheme::Bearer,
        }
    }

    pub(super) fn endpoint(self, config: &ProviderConfig, model: &str, call: GeminiCall) -> String {
        let action = match call {
            GeminiCall::Stream => "streamGenerateContent?alt=sse",
            GeminiCall::Image => "generateContent",
        };
        let (default_base, version_path) = match (self, call) {
            (Self::Developer, GeminiCall::Stream) => (GOOGLE_API_BASE_URL, "/v1beta"),
            (Self::Developer, GeminiCall::Image) => (GOOGLE_API_BASE_URL, "/v1"),
            (Self::Vertex, _) => ("", ""),
        };
        config.endpoint(
            default_base,
            &format!("{version_path}/models/{model}:{action}"),
        )
    }

    /// Builds a generation request with the service's redirect policy.
    pub(super) fn post(
        self,
        client: &dyn JsonHttpClient,
        endpoint: &str,
    ) -> JsonHttpRequestBuilder {
        let request = client.post(endpoint);
        match self {
            Self::Developer => request,
            Self::Vertex => request.without_redirects(),
        }
    }

    pub(super) fn synthetic_tool_call_prefix(self) -> &'static str {
        match self {
            Self::Developer => "google_function_call:",
            Self::Vertex => "vertex_function_call:",
        }
    }

    pub(super) fn portable_tool_id(self, id: &str) -> Option<String> {
        (self == Self::Developer).then(|| id.to_owned())
    }

    pub(super) fn is_model_armor(self, reason: &str) -> bool {
        self == Self::Vertex && reason == "MODEL_ARMOR"
    }
}
