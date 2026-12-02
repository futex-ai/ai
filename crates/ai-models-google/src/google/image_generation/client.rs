//! Gemini image generation transport client.

use std::{sync::Arc, time::Duration};

use ai_interface::{
    ErrorKind, ImageGenerationError, ImageGenerationRequest, ImageGenerationResponse,
    ImageGenerationResult, ImageGenerator, ModelSpec,
};
use ai_models_core::{Clock, ProviderConfig, SuccessfulResponse, SystemClock};
use async_trait::async_trait;
use json_http::{DynJsonHttpAuth, DynJsonHttpClient};

use crate::google::{
    api::{GeminiApi, GeminiCall},
    error_context,
};
use crate::{PROVIDER_ID, vertex::is_http_endpoint};

use super::{
    error::{classify_request_error, classify_status},
    request::build_request,
    response::parse_response,
};

const DEFAULT_IMAGE_TIMEOUT: Duration = Duration::from_secs(120);

/// Gemini image generator for the shared image interface.
#[derive(Clone)]
pub struct GoogleImageGenerator {
    http_client: DynJsonHttpClient,
    model_id: String,
    config: ProviderConfig,
    endpoint_override: Option<String>,
    pub(super) timeout: Duration,
    clock: Arc<dyn Clock>,
    api: GeminiApi,
}

impl GoogleImageGenerator {
    /// Builds a Gemini Developer API image generator from shared provider settings.
    pub fn from_config(
        http_client: DynJsonHttpClient,
        spec: ModelSpec,
        config: ProviderConfig,
    ) -> Self {
        Self::with_config(http_client, spec.provider_model_id.into_owned(), config)
    }

    /// Builds an image generator on a validated Vertex publisher route.
    pub(crate) fn from_vertex_config(
        http_client: DynJsonHttpClient,
        spec: ModelSpec,
        config: ProviderConfig,
    ) -> Self {
        Self {
            api: GeminiApi::Vertex,
            ..Self::from_config(http_client, spec, config)
        }
    }

    /// Builds a Google image generator from an injected client and explicit API key.
    pub fn new(
        http_client: DynJsonHttpClient,
        model_id: impl Into<String>,
        api_key: impl Into<String>,
    ) -> Self {
        Self::with_config(
            http_client,
            model_id.into(),
            ProviderConfig::new(PROVIDER_ID, api_key),
        )
    }

    /// Builds a Google image generator from an injected client and auth hook.
    pub fn with_auth(
        http_client: DynJsonHttpClient,
        model_id: impl Into<String>,
        auth: DynJsonHttpAuth,
    ) -> Self {
        Self::with_config(
            http_client,
            model_id.into(),
            ProviderConfig::with_auth(PROVIDER_ID, auth),
        )
    }

    fn with_config(
        http_client: DynJsonHttpClient,
        model_id: String,
        config: ProviderConfig,
    ) -> Self {
        Self {
            http_client,
            model_id,
            endpoint_override: None,
            timeout: config
                .timeouts
                .total_timeout
                .unwrap_or(DEFAULT_IMAGE_TIMEOUT),
            clock: Arc::new(SystemClock),
            api: GeminiApi::Developer,
            config,
        }
    }

    /// Uses an injected wall clock for response retry dates.
    pub fn with_clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.clock = clock;
        self
    }

    /// Overrides the generated provider endpoint.
    pub fn with_endpoint(mut self, endpoint: impl Into<String>) -> Self {
        self.endpoint_override = Some(endpoint.into());
        self
    }

    /// Overrides the request timeout.
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    pub(super) fn endpoint(&self) -> String {
        self.endpoint_override.clone().unwrap_or_else(|| {
            self.api
                .endpoint(&self.config, &self.model_id, GeminiCall::Image)
        })
    }
}

#[async_trait]
impl ImageGenerator for GoogleImageGenerator {
    async fn generate(
        &self,
        request: &ImageGenerationRequest,
    ) -> ImageGenerationResult<ImageGenerationResponse> {
        let context = error_context::for_api(self.api, &self.model_id, self.clock.clone());
        self.config.capture_secrets(&context);
        let endpoint = self.endpoint();
        if self.api == GeminiApi::Vertex
            && self.endpoint_override.is_some()
            && !is_http_endpoint(&endpoint)
        {
            return Err(ImageGenerationError::new(
                context.core(ErrorKind::InvalidRequest, "invalid Vertex AI endpoint"),
            ));
        }
        let body = build_request(&context, self.api, request)?;
        let request = match self
            .config
            .apply_headers(
                self.api
                    .post(self.http_client.as_ref(), &endpoint)
                    .auth(context.capture_auth(self.config.auth(self.api.auth_scheme())))
                    .timeout(self.timeout),
                &endpoint,
            )
            .json(body)
        {
            Ok(request) => request,
            Err(source) => return Err(classify_request_error(&context, source)),
        };
        let response = match request.send_value().await {
            Ok(response) => response,
            Err(source) => return Err(classify_request_error(&context, source)),
        };
        let response = match SuccessfulResponse::check(response.status, response) {
            Ok(response) => response.into_inner(),
            Err(response) => {
                return Err(classify_status(
                    &context,
                    response.status,
                    &response.headers,
                    &response.body,
                ));
            }
        };
        let context = context.for_response(&response.headers);
        parse_response(
            &context,
            self.api,
            &response.headers,
            &self.model_id,
            response.body,
        )
    }
}
