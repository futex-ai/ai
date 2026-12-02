//! Gemini generate-content model client.

mod api;
mod contents;
mod error_context;
mod image_generation;
mod legacy;
mod request;
mod request_types;
mod response;
mod state;
mod stream;
mod thinking;
mod tool_config;
mod video_generation;

pub use image_generation::GoogleImageGenerator;
pub use legacy::GoogleLegacyProviderConverter;
pub use video_generation::GoogleVideoGenerator;

use std::{sync::Arc, time::Duration};

use ai_interface::{
    DynModelEventStream, ErrorKind, Model, ModelError, ModelRequest, ModelResult, ModelSpec,
};
use ai_models_core::{
    Clock, ProviderConfig, SystemClock, classify_json_http_stream_error, resolve_controls,
    synthetic_tool_call_scope,
};
use async_trait::async_trait;
use json_http::{DynJsonHttpAuth, DynJsonHttpClient};

use crate::PROVIDER_ID;

use self::api::{GeminiApi, GeminiCall};

const GOOGLE_API_BASE_URL: &str = "https://generativelanguage.googleapis.com";
const COMPLETION_TIMEOUT: Duration = Duration::from_secs(3_600);
const STREAM_IDLE_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Clone)]
/// Google-backed `ai_interface::Model` implementation.
pub struct GoogleModel {
    http_client: DynJsonHttpClient,
    spec: ModelSpec,
    config: ProviderConfig,
    clock: Arc<dyn Clock>,
    api: GeminiApi,
}

impl GoogleModel {
    /// Builds a Gemini Developer API model from shared provider settings.
    pub fn from_config(
        http_client: DynJsonHttpClient,
        spec: ModelSpec,
        config: ProviderConfig,
    ) -> Self {
        Self {
            http_client,
            spec,
            config,
            clock: Arc::new(SystemClock),
            api: GeminiApi::Developer,
        }
    }

    /// Builds a model on a validated Vertex publisher route.
    pub(crate) fn from_vertex_config(
        http_client: DynJsonHttpClient,
        mut spec: ModelSpec,
        config: ProviderConfig,
    ) -> Self {
        spec.provider = GeminiApi::Vertex.provider_id();
        Self {
            api: GeminiApi::Vertex,
            ..Self::from_config(http_client, spec, config)
        }
    }

    /// Builds a Google model from an explicit API key.
    pub fn new(
        http_client: DynJsonHttpClient,
        spec: ModelSpec,
        api_key: impl Into<String>,
    ) -> Self {
        Self::from_config(http_client, spec, ProviderConfig::new(PROVIDER_ID, api_key))
    }

    /// Builds a Google model from an explicit auth hook.
    pub fn with_auth(
        http_client: DynJsonHttpClient,
        spec: ModelSpec,
        auth: DynJsonHttpAuth,
    ) -> Self {
        Self::with_catalog_auth(http_client, spec, auth)
    }

    /// Builds a Google model from catalog metadata and an explicit auth hook.
    pub fn with_catalog_auth(
        http_client: DynJsonHttpClient,
        spec: ModelSpec,
        auth: DynJsonHttpAuth,
    ) -> Self {
        Self::from_config(
            http_client,
            spec,
            ProviderConfig::with_auth(PROVIDER_ID, auth),
        )
    }

    /// Uses an injected wall clock for response retry dates.
    pub fn with_clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.clock = clock;
        self
    }
}

#[async_trait]
impl Model for GoogleModel {
    async fn stream(&self, request: &ModelRequest) -> ModelResult<DynModelEventStream> {
        let context =
            error_context::for_api(self.api, &self.spec.provider_model_id, self.clock.clone());
        self.config.capture_secrets(&context);
        let controls = match resolve_controls(request, &self.spec) {
            Ok(controls) => controls,
            Err(error) => return Err(context.apply_model_error(error)),
        };
        let response_schema = request.response_schema.as_ref();
        let synthetic_tool_call_scope = synthetic_tool_call_scope(request);
        let endpoint = self.api.endpoint(
            &self.config,
            &self.spec.provider_model_id,
            GeminiCall::Stream,
        );
        let builder = self.config.apply_headers(
            self.api
                .post(self.http_client.as_ref(), &endpoint)
                .auth(context.capture_auth(self.config.auth(self.api.auth_scheme())))
                .timeout(
                    controls
                        .total_timeout
                        .or(self.config.timeouts.total_timeout)
                        .unwrap_or(COMPLETION_TIMEOUT),
                )
                .idle_timeout(
                    self.config
                        .timeouts
                        .idle_timeout
                        .unwrap_or(STREAM_IDLE_TIMEOUT),
                ),
            &endpoint,
        );
        let builder = match builder.json(request::build_request(
            &context,
            self.api,
            &self.spec.provider_model_id,
            request,
            &controls,
        )?) {
            Ok(builder) => builder,
            Err(source) => {
                return Err(ModelError::with_source(
                    context.core(ErrorKind::Internal, "internal error"),
                    context.source(source),
                ));
            }
        };
        let stream = match builder.send_sse().await {
            Ok(stream) => stream,
            Err(source) => {
                return Err(classify_json_http_stream_error(&context, 0, source));
            }
        };
        Ok(stream::open(
            stream,
            context,
            self.api,
            &self.spec,
            controls.effort,
            synthetic_tool_call_scope,
            response_schema.cloned(),
        ))
    }
}

#[cfg(test)]
#[path = "_tests_/error_context_support.rs"]
mod error_context_support;
#[cfg(test)]
#[path = "_tests_/google/mod.rs"]
mod google_tests;

#[cfg(test)]
#[path = "_tests_/error_context_tests.rs"]
mod error_context_tests;

#[cfg(test)]
#[path = "_tests_/auth_context_tests.rs"]
mod auth_context_tests;
