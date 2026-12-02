//! Standard Vertex AI publisher routes and local configuration errors.

use ai_interface::ModelSpec;
use ai_models_core::ProviderConfig;
use json_http::{DynJsonHttpAuth, DynJsonHttpClient};
use thiserror::Error;
use url::Url;

use crate::{GoogleImageGenerator, GoogleModel};

use super::PROVIDER_ID;

/// Configuration errors reported before Vertex AI sends a request.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum VertexConfigError {
    /// The project is missing or cannot be used as a route segment.
    #[error("[ai_models_google/vertex] invalid Google Cloud project")]
    InvalidProject,
    /// The location is missing or cannot be used in a project route and host.
    #[error("[ai_models_google/vertex] invalid Vertex AI location")]
    InvalidLocation,
    /// The configuration is missing the publisher base URL.
    #[error("[ai_models_google/vertex] missing publisher base URL")]
    MissingBaseUrl,
    /// The publisher base URL is unsafe or is not an absolute HTTP URL.
    #[error("[ai_models_google/vertex] invalid publisher base URL")]
    InvalidBaseUrl,
    /// The model ID is missing or cannot be used as a route segment.
    #[error("[ai_models_google/vertex] invalid publisher model ID")]
    InvalidModelId,
}

/// Builds settings from a Cloud project, an explicit location and a bearer auth hook.
pub fn provider_config(
    project: &str,
    location: &str,
    auth: DynJsonHttpAuth,
) -> Result<ProviderConfig, VertexConfigError> {
    if !is_cloud_identifier(project) {
        return Err(VertexConfigError::InvalidProject);
    }
    if !is_cloud_identifier(location) {
        return Err(VertexConfigError::InvalidLocation);
    }
    let host = match location {
        "global" => "aiplatform.googleapis.com".to_owned(),
        "us" | "eu" => format!("aiplatform.{location}.rep.googleapis.com"),
        _ => format!("{location}-aiplatform.googleapis.com"),
    };
    Ok(
        ProviderConfig::with_auth(PROVIDER_ID, auth).with_base_url(format!(
            "https://{host}/v1/projects/{project}/locations/{location}/publishers/google"
        )),
    )
}

/// Builds a Vertex AI chat model from shared settings.
pub fn model_from_config(
    http_client: DynJsonHttpClient,
    spec: ModelSpec,
    config: ProviderConfig,
) -> Result<GoogleModel, VertexConfigError> {
    validate(&spec, &config)?;
    Ok(GoogleModel::from_vertex_config(http_client, spec, config))
}

/// Builds a Vertex AI image generator from shared settings.
pub fn image_from_config(
    http_client: DynJsonHttpClient,
    spec: ModelSpec,
    config: ProviderConfig,
) -> Result<GoogleImageGenerator, VertexConfigError> {
    validate(&spec, &config)?;
    Ok(GoogleImageGenerator::from_vertex_config(
        http_client,
        spec,
        config,
    ))
}

fn validate(spec: &ModelSpec, config: &ProviderConfig) -> Result<(), VertexConfigError> {
    let base_url = config
        .base_url
        .as_deref()
        .ok_or(VertexConfigError::MissingBaseUrl)?;
    if !is_http_endpoint(base_url) {
        return Err(VertexConfigError::InvalidBaseUrl);
    }
    let model_id = spec.provider_model_id.as_bytes();
    if !model_id.first().is_some_and(u8::is_ascii_alphanumeric)
        || !model_id
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    {
        return Err(VertexConfigError::InvalidModelId);
    }
    Ok(())
}

pub(crate) fn is_http_endpoint(value: &str) -> bool {
    if value
        .bytes()
        .any(|byte| byte.is_ascii_whitespace() || byte.is_ascii_control() || byte == b'\\')
    {
        return false;
    }
    let Some((scheme, authority_and_path)) = value.split_once("://") else {
        return false;
    };
    if !scheme.eq_ignore_ascii_case("https") && !scheme.eq_ignore_ascii_case("http") {
        return false;
    }
    let authority = authority_and_path.split('/').next().unwrap_or_default();
    if authority.is_empty() || authority.contains('@') {
        return false;
    }
    Url::parse(value)
        .is_ok_and(|url| url.host().is_some() && url.query().is_none() && url.fragment().is_none())
}

fn is_cloud_identifier(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.first().is_some_and(is_cloud_alphanumeric)
        && bytes.last().is_some_and(is_cloud_alphanumeric)
        && bytes
            .iter()
            .all(|byte| is_cloud_alphanumeric(byte) || *byte == b'-')
}

fn is_cloud_alphanumeric(byte: &u8) -> bool {
    byte.is_ascii_lowercase() || byte.is_ascii_digit()
}
