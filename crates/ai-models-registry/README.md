# ai-models-registry

`ai-models-registry` builds provider adapters from shared model specs and
provider settings. Hosts depend on this crate to select adapters without
repeating provider matches. The host supplies the HTTP client and credentials.

## Responsibilities

- Store one `ProviderConfig` for each provider.
- Build model, image, video, transcription, and judgment adapters.
- Combine the catalogs and stored-message converters of included providers.
- Return typed construction errors without making a provider request.

## What This Crate Does

`Registry` stores an injected `DynJsonHttpClient`. `with_provider` and `insert`
replace earlier settings for the same provider. `model`, `image`, `video`,
`transcription`, and `judgment` return shared trait objects. Each adapter uses
the supplied spec, client, and config. The host adds retry, fallback,
concurrency, and pricing layers after construction.

Every provider except TypeSafe builds models. OpenAI, the Gemini Developer
API, and Vertex AI build image adapters. The Gemini Developer API builds
video adapters. OpenAI builds transcription adapters. OpenAI and TypeSafe
build judgment adapters. No catalog lists a video or transcription model.
A host builds those adapters from a custom spec that names the provider
model. A video adapter keeps its 600-second total timeout and 10-second poll
interval unless the config sets them.

`ProviderConfig` and `ProviderTimeouts` are exported from `ai-models-core`.
The config supplies the base URL, API key or auth hook, extra headers, and
timeouts. Construction reads no environment variable or secret store.

The default features include all providers. The provider features are
`anthropic`, `deepseek`, `google`, `kimi`, `minimax`, `openai`, `qwen`,
`typesafe`, `vertex`, and `xai`. The five compatible providers share one
optional `ai-models-compat` dependency. Each of those features includes one
dialect. You can enable `vertex` independently of `google`.

`catalog()` and `Registry::catalog()` combine included catalogs in
alphabetical provider order. They preserve the order within each catalog.
`Registry::converter()` composes included stored-message converters. The
shared converter preserves items from absent providers as provider state.

`BuildError` reports a missing config, an excluded provider, or an unsupported
modality. It also reports a missing Vertex base URL or invalid Vertex settings.
`Modality` names the requested adapter kind, including `Modality::Video`.

Provider crates keep their public constructors. Prefer the registry in new code.

## Quick Start

```rust
use std::sync::Arc;

use ai_interface::{DynJudgmentModel, DynModel, DynVideoGenerator, ModelSpec, ProviderId};
use ai_models_registry::{BuildResult, ProviderConfig, Registry};
use json_http::ReqwestJsonHttpClient;

fn registry() -> Registry {
    Registry::new(Arc::new(ReqwestJsonHttpClient::new()))
        .with_provider(ProviderConfig::new(ProviderId::new("google"), "demo-key"))
        .with_provider(ProviderConfig::new(ai_models_openai::PROVIDER_ID, "demo-key"))
}

fn build(spec: &ModelSpec) -> BuildResult<DynModel> {
    registry().model(spec)
}

fn build_judgment() -> BuildResult<DynJudgmentModel> {
    registry().judgment(&ai_models_openai::GPT_6_LUNA)
}

fn build_video(model_id: String) -> BuildResult<DynVideoGenerator> {
    // No catalog lists a video model, so the host names the provider model.
    let spec = ModelSpec::custom(
        ai_models_google::PROVIDER_ID,
        model_id,
        &ai_models_google::CUSTOM_DEFAULTS,
    );
    registry().video(&spec)
}
```

To build Vertex chat or image adapters, register the settings from
`ai_models_google::vertex::provider_config` and use a Vertex catalog spec.
One registry can hold separate `google` and `vertex` settings. For Cloud
prerequisites and sample code, see the
[Vertex AI quick start](../ai-models-google/README.md#vertex-ai).

## Development

```sh
cargo test -p ai-models-registry
cargo test -p ai-models-registry --no-default-features
cargo clippy -p ai-models-registry --all-targets --all-features -- -D warnings
```

### Key Code

- `src/registry.rs`: `Registry`, provider config storage, and adapter builders.
- `src/models.rs`: conversational model construction for each included provider.
- `src/modalities.rs`: image, transcription, judgment, and video construction.
- `src/providers.rs`: the feature-selected combined catalog and converter.
- `src/error.rs`: `BuildError`, `BuildResult`, and `Modality`.

### Related Docs

- [Architecture](../../docs/architecture.md)
- [Provider registry](../../docs/protocol/provider-registry.md)
- [OpenAI judgment provider](../../docs/protocol/openai-judgment-provider.md)
- [Model capabilities](../../docs/protocol/model-capabilities.md)
- [Conversation parts](../../docs/protocol/conversation-parts.md)
- [Shared config and adapter helpers](../ai-models-core/README.md)
- [JSON HTTP client](../json-http/README.md)
