//! Provider catalogs and settings for live and offline probes.

use std::collections::BTreeMap;
use std::env;
use std::iter;
use std::sync::Arc;

use ai_interface::{Effort, ModelFeature, ModelSpec, ProviderId};
use ai_models_google::vertex;
use ai_models_registry::{ProviderConfig, catalog};
use json_http::StaticHeaderAuth;

use super::live_vertex;

const API_KEY_ENV: &str = "LIVE_MODEL_API_KEY";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum LiveProvider {
    Anthropic,
    DeepSeek,
    Google,
    Kimi,
    MiniMax,
    OpenAi,
    Qwen,
    Vertex,
    Xai,
}

#[derive(Clone, Debug)]
/// One paid catalog probe with an explicit request effort.
pub(super) struct LiveProbe {
    /// Provider model facts used to build the adapter.
    pub(super) spec: ModelSpec,
    /// Existing catalog effort selected for this probe.
    pub(super) effort: Option<Effort>,
}

impl LiveProvider {
    pub(super) const ALL: [Self; 9] = [
        Self::Anthropic,
        Self::DeepSeek,
        Self::Google,
        Self::Kimi,
        Self::MiniMax,
        Self::OpenAi,
        Self::Qwen,
        Self::Vertex,
        Self::Xai,
    ];

    pub(super) fn from_id(provider: ProviderId) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|candidate| candidate.provider_id() == provider)
    }

    pub(super) fn provider_id(self) -> ProviderId {
        match self {
            Self::Anthropic => ai_models_anthropic::PROVIDER_ID,
            Self::DeepSeek => ai_models_compat::deepseek::PROVIDER_ID,
            Self::Google => ai_models_google::PROVIDER_ID,
            Self::Kimi => ai_models_compat::kimi::PROVIDER_ID,
            Self::MiniMax => ai_models_compat::minimax::PROVIDER_ID,
            Self::OpenAi => ai_models_openai::PROVIDER_ID,
            Self::Qwen => ai_models_compat::qwen::PROVIDER_ID,
            Self::Vertex => vertex::PROVIDER_ID,
            Self::Xai => ai_models_compat::xai::PROVIDER_ID,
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

    pub(super) fn chat_catalog(self) -> Vec<ModelSpec> {
        self.catalog()
            .into_iter()
            .filter(|model| {
                !model.has_feature(ModelFeature::ImageGeneration)
                    && !model.has_feature(ModelFeature::Judgment)
                    && !model.has_feature(ModelFeature::VideoGeneration)
            })
            .collect()
    }

    /// Expands each chat spec with its default effort first.
    pub(super) fn chat_probes(self) -> Vec<LiveProbe> {
        self.chat_catalog()
            .into_iter()
            .flat_map(|spec| {
                let default_effort = spec.default_effort;
                iter::once(default_effort)
                    .chain(
                        spec.efforts
                            .iter()
                            .map(Some)
                            .filter(move |effort| *effort != default_effort),
                    )
                    .map(move |effort| LiveProbe {
                        spec: spec.clone(),
                        effort,
                    })
            })
            .collect()
    }

    /// Loads the selected provider's credentials and route.
    pub(super) fn live_config(self) -> ProviderConfig {
        match self {
            Self::Vertex => live_vertex::live_config(),
            _ => self.api_key_config(live_api_key()),
        }
    }

    /// Builds settings for registry construction without real credentials.
    pub(super) fn placeholder_config(self) -> ProviderConfig {
        match self {
            Self::Vertex => live_vertex::placeholder_config(),
            _ => self.api_key_config("credential-free-construction-key".to_owned()),
        }
    }

    fn api_key_config(self, api_key: String) -> ProviderConfig {
        let auth = match self {
            Self::Anthropic => {
                StaticHeaderAuth::new(BTreeMap::from([("x-api-key".to_owned(), api_key)]))
            }
            Self::Google => {
                StaticHeaderAuth::new(BTreeMap::from([("x-goog-api-key".to_owned(), api_key)]))
            }
            Self::Vertex => unreachable!("Vertex AI requires Cloud project credentials"),
            _ => StaticHeaderAuth::bearer_token(api_key),
        };
        ProviderConfig::with_auth(self.provider_id(), Arc::new(auth))
    }
}

fn live_api_key() -> String {
    let api_key = env::var(API_KEY_ENV)
        .unwrap_or_else(|_| panic!("{API_KEY_ENV} must contain the provider API credential"));
    assert!(
        !api_key.trim().is_empty(),
        "{API_KEY_ENV} must not be empty"
    );
    api_key
}

#[test]
fn live_probe_efforts_keep_the_default_first_without_duplicate_pairs() {
    let probes = LiveProvider::Kimi.chat_probes();

    assert_eq!(
        probes.iter().map(|probe| probe.effort).collect::<Vec<_>>(),
        vec![Some(Effort::Max), Some(Effort::Low), Some(Effort::High)]
    );
}
