//! Typed adapter construction failures without credentials or transport diagnostics.

use ai_interface::ProviderId;
#[cfg(feature = "vertex")]
use ai_models_google::vertex::{self, VertexConfigError};
use thiserror::Error;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
/// Adapter boundary requested from a provider.
pub enum Modality {
    /// A streaming conversational model.
    Model,
    /// An image generator or editor.
    Image,
    /// An audio transcriber.
    Transcription,
    /// A typed judgment model.
    Judgment,
    /// A video generator.
    Video,
}

#[derive(Clone, Debug, Eq, Error, PartialEq)]
/// Failures that prevent the registry from building an adapter.
pub enum BuildError {
    /// The provider has no stored configuration.
    #[error("[ai_models_registry/error] provider `{provider}` has no configuration")]
    MissingConfig {
        /// Provider selected by the model spec.
        provider: ProviderId,
    },
    /// The provider needs an explicit endpoint prefix.
    #[error("[ai_models_registry/error] provider `{provider}` has no base URL")]
    MissingBaseUrl {
        /// Provider selected by the model spec.
        provider: ProviderId,
    },
    /// The Vertex endpoint or model name is invalid.
    #[cfg(feature = "vertex")]
    #[error("[ai_models_registry/error] invalid Vertex configuration: {source}")]
    InvalidVertexConfig {
        /// Safe detail about the invalid Vertex setting.
        #[source]
        source: VertexConfigError,
    },
    /// No enabled feature includes this provider.
    #[error("[ai_models_registry/error] provider `{provider}` is not included")]
    ProviderNotIncluded {
        /// Provider selected by the model spec.
        provider: ProviderId,
    },
    /// The included provider has no adapter of the requested modality.
    #[error("[ai_models_registry/error] provider `{provider}` has no {modality:?} adapter")]
    UnsupportedModality {
        /// Provider selected by the model spec.
        provider: ProviderId,
        /// Requested adapter boundary.
        modality: Modality,
    },
}

#[cfg(feature = "vertex")]
impl BuildError {
    pub(crate) fn vertex(source: VertexConfigError) -> Self {
        match source {
            VertexConfigError::MissingBaseUrl => Self::MissingBaseUrl {
                provider: vertex::PROVIDER_ID,
            },
            source => Self::InvalidVertexConfig { source },
        }
    }
}

/// Result of constructing one adapter from a model spec.
pub type BuildResult<T> = Result<T, BuildError>;
