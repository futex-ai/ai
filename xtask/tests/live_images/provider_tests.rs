//! Image-provider catalogs, authentication, and adapter construction tests.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use ai_interface::{ModelFeature, ModelSpec, ProviderId};
use ai_models_google::vertex;
use ai_models_registry::{ProviderConfig, Registry, catalog};
use json_http::{JsonHttpClient, ReqwestJsonHttpClient, StaticHeaderAuth};

use super::live_vertex;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum LiveImageProvider {
    Google,
    OpenAi,
    Vertex,
}

impl LiveImageProvider {
    pub(super) const ALL: [Self; 3] = [Self::Google, Self::OpenAi, Self::Vertex];

    pub(super) fn from_id(provider: ProviderId) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|candidate| candidate.provider_id() == provider)
    }

    pub(super) fn provider_id(self) -> ProviderId {
        match self {
            Self::Google => ai_models_google::PROVIDER_ID,
            Self::OpenAi => ai_models_openai::PROVIDER_ID,
            Self::Vertex => vertex::PROVIDER_ID,
        }
    }

    pub(super) fn catalog(self) -> Vec<ModelSpec> {
        catalog()
            .all()
            .iter()
            .filter(|model| model.provider == self.provider_id())
            .cloned()
            .collect()
    }

    pub(super) fn image_catalog(self) -> Vec<ModelSpec> {
        filter_image_catalog(self.catalog())
    }

    /// Builds settings for an image provider that uses an API key.
    pub(super) fn api_key_config(self, api_key: String) -> ProviderConfig {
        let auth = match self {
            Self::Google => {
                StaticHeaderAuth::new(BTreeMap::from([("x-goog-api-key".to_owned(), api_key)]))
            }
            Self::OpenAi => StaticHeaderAuth::bearer_token(api_key),
            Self::Vertex => unreachable!("Vertex AI requires Cloud project credentials"),
        };
        ProviderConfig::with_auth(self.provider_id(), Arc::new(auth))
    }

    fn placeholder_config(self) -> ProviderConfig {
        match self {
            Self::Vertex => live_vertex::placeholder_config(),
            _ => self.api_key_config("credential-free-construction-key".to_owned()),
        }
    }
}

fn filter_image_catalog(catalog: Vec<ModelSpec>) -> Vec<ModelSpec> {
    catalog
        .into_iter()
        .filter(|model| model.has_feature(ModelFeature::ImageGeneration))
        .collect()
}

#[test]
fn registry_covers_every_image_capable_provider() {
    let expected = all_known_models()
        .into_iter()
        .filter(|model| model.has_feature(ModelFeature::ImageGeneration))
        .map(|model| model.provider)
        .collect::<BTreeSet<_>>();
    let actual = LiveImageProvider::ALL
        .iter()
        .map(|provider| provider.provider_id())
        .collect::<BTreeSet<_>>();

    assert_eq!(actual, expected);
}

#[test]
fn every_registered_provider_has_only_its_image_entries() {
    for provider in LiveImageProvider::ALL {
        let catalog = provider.catalog();
        let image_catalog = provider.image_catalog();

        assert!(
            !catalog.is_empty(),
            "{provider:?} catalog must not be empty"
        );
        assert!(
            !image_catalog.is_empty(),
            "{provider:?} image catalog must not be empty"
        );
        assert!(
            image_catalog.iter().all(|model| {
                model.provider == provider.provider_id()
                    && model.has_feature(ModelFeature::ImageGeneration)
            }),
            "{provider:?} image catalog contained an invalid entry"
        );
    }
}

#[test]
fn image_only_catalog_is_a_valid_filter_input() {
    let catalog = LiveImageProvider::ALL
        .into_iter()
        .flat_map(LiveImageProvider::catalog)
        .filter(|model| model.has_feature(ModelFeature::ImageGeneration))
        .collect::<Vec<_>>();

    assert!(!catalog.is_empty(), "expected image-only catalog entries");
    assert_eq!(filter_image_catalog(catalog.clone()), catalog);
}

#[test]
fn image_catalog_excludes_non_image_entries() {
    let catalog = LiveImageProvider::ALL
        .into_iter()
        .flat_map(LiveImageProvider::catalog)
        .collect::<Vec<_>>();
    let image_catalog = filter_image_catalog(catalog.clone());

    assert!(
        catalog.len() > image_catalog.len(),
        "registered catalogs must provide a global non-image exclusion case"
    );
    assert!(
        image_catalog
            .iter()
            .all(|model| model.has_feature(ModelFeature::ImageGeneration)),
        "image catalog included a non-image model"
    );
}

#[test]
fn registry_constructs_every_dynamic_image_adapter_without_network_access() {
    let client: Arc<dyn JsonHttpClient> = Arc::new(ReqwestJsonHttpClient::new());

    for provider in LiveImageProvider::ALL {
        assert_eq!(
            LiveImageProvider::from_id(provider.provider_id()),
            Some(provider)
        );
        let registry = Registry::new(client.clone()).with_provider(provider.placeholder_config());
        for model in provider.image_catalog() {
            let _generator = registry
                .image(&model)
                .expect("registered image provider and config");
        }
    }

    for provider in non_image_provider_kinds() {
        assert_eq!(LiveImageProvider::from_id(provider), None);
    }
}

fn all_known_models() -> Vec<ai_interface::ModelSpec> {
    catalog().all().to_vec()
}

fn non_image_provider_kinds() -> [ProviderId; 8] {
    [
        ai_interface::MOCK_PROVIDER,
        ai_models_anthropic::PROVIDER_ID,
        ai_models_compat::deepseek::PROVIDER_ID,
        ai_models_compat::kimi::PROVIDER_ID,
        ai_models_compat::minimax::PROVIDER_ID,
        ai_models_compat::qwen::PROVIDER_ID,
        ai_models_typesafe::PROVIDER_ID,
        ai_models_compat::xai::PROVIDER_ID,
    ]
}
