//! Vertex constructors derive and validate routes before calling transport or auth.

use std::sync::Arc;

use ai_models_core::ProviderConfig;
use json_http::{DynJsonHttpAuth, DynJsonHttpClient, TransportBackedJsonHttpClient};
use unimock::Unimock;

use crate::vertex::{
    GEMINI_3_1_FLASH_IMAGE, GEMINI_3_5_FLASH_LITE, PROVIDER_ID, VertexConfigError,
    image_from_config, model_from_config, provider_config,
};

#[test]
fn derives_publisher_routes_for_global_multiregional_and_regional_locations() {
    for (location, host) in [
        ("global", "aiplatform.googleapis.com"),
        ("us", "aiplatform.us.rep.googleapis.com"),
        ("eu", "aiplatform.eu.rep.googleapis.com"),
        ("us-central1", "us-central1-aiplatform.googleapis.com"),
    ] {
        let config = provider_config("cloud-project", location, unused_auth()).unwrap();
        assert_eq!(config.provider, PROVIDER_ID);
        assert_eq!(
            config.base_url,
            Some(format!(
                "https://{host}/v1/projects/cloud-project/locations/{location}/publishers/google"
            ))
        );
    }
}

#[test]
fn rejects_project_or_location_values_that_can_change_the_route() {
    for (project, location, expected) in [
        ("", "global", VertexConfigError::InvalidProject),
        ("project/other", "global", VertexConfigError::InvalidProject),
        ("project", "", VertexConfigError::InvalidLocation),
        (
            "project",
            "proxy.example",
            VertexConfigError::InvalidLocation,
        ),
    ] {
        assert_eq!(
            provider_config(project, location, unused_auth()).err(),
            Some(expected),
            "{project:?}, {location:?}"
        );
    }
}

#[test]
fn rejects_absent_or_unsafe_publisher_base_urls() {
    for (base, expected) in [
        (None, VertexConfigError::MissingBaseUrl),
        (Some("/publisher"), VertexConfigError::InvalidBaseUrl),
        (
            Some("ftp://proxy.example/publisher"),
            VertexConfigError::InvalidBaseUrl,
        ),
        (
            Some("https://user:token@proxy.example/publisher"),
            VertexConfigError::InvalidBaseUrl,
        ),
        (
            Some("https://@proxy.example/publisher"),
            VertexConfigError::InvalidBaseUrl,
        ),
        (
            Some("https://proxy.example/publisher?token=value"),
            VertexConfigError::InvalidBaseUrl,
        ),
        (
            Some("https://proxy.example/publisher#section"),
            VertexConfigError::InvalidBaseUrl,
        ),
    ] {
        let mut config = ProviderConfig::with_auth(PROVIDER_ID, unused_auth());
        config.base_url = base.map(ToOwned::to_owned);
        assert_eq!(
            model_from_config(unused_client(), GEMINI_3_5_FLASH_LITE, config.clone()).err(),
            Some(expected),
            "{base:?}"
        );
        assert_eq!(
            image_from_config(unused_client(), GEMINI_3_1_FLASH_IMAGE, config).err(),
            Some(expected),
            "{base:?}"
        );
    }
}

#[test]
fn rejects_model_ids_with_resource_names_or_route_delimiters() {
    for id in [
        "",
        "..",
        "models/gemini-3.5-flash-lite",
        "gemini-3.5-flash-lite:generateContent",
        "gemini%2fother",
    ] {
        let config = provider_config("cloud-project", "global", unused_auth()).unwrap();
        let mut spec = GEMINI_3_5_FLASH_LITE;
        spec.provider_model_id = id.into();
        assert_eq!(
            model_from_config(unused_client(), spec, config).err(),
            Some(VertexConfigError::InvalidModelId),
            "{id:?}"
        );
    }
}

fn unused_auth() -> DynJsonHttpAuth {
    Arc::new(Unimock::new(()))
}

fn unused_client() -> DynJsonHttpClient {
    Arc::new(TransportBackedJsonHttpClient::new(Arc::new(Unimock::new(
        (),
    ))))
}
