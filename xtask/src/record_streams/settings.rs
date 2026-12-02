//! Credential selection for one explicit recording run.

use ai_interface::ProviderId;
use ai_models_google::vertex::provider_config;
use ai_models_registry::ProviderConfig;
use ai_testkit::{provider::Provider, storage::ScenarioRecording};
use json_http::test_support::Redactor;

use crate::error::{Error, Result};

use super::vertex_fixture::VertexFixture;

/// Selects an authenticated model and protects private recording inputs.
pub(super) struct RecordingSettings {
    /// Provider selected by the command.
    pub(super) provider: Provider,
    /// Settings for live requests, with credentials held by the auth hook.
    pub(super) config: ProviderConfig,
    /// Sanitizer for captured provider events and errors.
    pub(super) redactor: Redactor,
    vertex: Option<VertexFixture>,
}

impl RecordingSettings {
    /// Reads only the environment values for the selected provider.
    pub(super) fn read(
        provider: Provider,
        lookup: &dyn Fn(&str) -> Option<String>,
    ) -> Result<Self> {
        let required = |name| {
            lookup(name)
                .filter(|value| !value.trim().is_empty())
                .ok_or(Error::MissingRecordSetting { name })
        };
        if provider == Provider::Vertex {
            let project = required("RECORD_VERTEX_PROJECT")?;
            let location = required("RECORD_VERTEX_LOCATION")?;
            let key = required("RECORD_VERTEX_ACCESS_TOKEN")?;
            let config = match provider_config(&project, &location, provider.auth(key.clone())) {
                Ok(config) => config,
                Err(source) => return Err(Error::RecordVertexSettings { source }),
            };
            return Ok(Self {
                provider,
                config,
                redactor: Redactor::new([key, project.clone()]),
                vertex: Some(VertexFixture::new(project)),
            });
        }

        let key = required("RECORD_API_KEY")?;
        Ok(Self {
            provider,
            config: ProviderConfig::new(ProviderId::new(provider.name()), &key),
            redactor: Redactor::new([key]),
            vertex: None,
        })
    }

    /// Removes the private Vertex project from the fixture before it is saved.
    pub(super) fn sanitize(&self, recording: &mut ScenarioRecording) {
        if let Some(vertex) = &self.vertex {
            vertex.sanitize(recording, &self.redactor);
        }
    }
}

#[cfg(test)]
#[path = "_tests_/settings_tests.rs"]
mod settings_tests;
