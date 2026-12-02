# Vertex AI support

Status: Active. Branch `calummoore/vertex-support-tad7` has no pull request yet. The pull request that completes the work deletes this plan.

Add Google Cloud Vertex AI support for Google-published Gemini models in a
standard Cloud project. The first release covers Gemini chat with streaming,
tool calls, structured output, and supported image and video input. It also
covers Gemini image generation and editing. A later release can add Vertex
Express, tuned endpoints, partner models, and Veo. Veo uses a different
operation polling method and response format.

## Design

- **User direction, 2026-12-02.** Cal requested a Vertex AI plan and allowed
  a separate adapter if that design fits better.
- **User approval, 2026-12-02.** Cal asked to implement this plan.
- **Design call, 2026-12-02.** Add a `vertex` provider to
  `ai-models-google`. Give it an independent registry feature and catalog.
  Reuse native Gemini request, stream, and image mapping where the wire
  contracts agree. Hosts can register `google` and `vertex` together with
  separate credentials, endpoints, and model IDs.
- **Design call, 2026-12-02.** Start with standard project endpoints and OAuth
  bearer authentication. The host supplies a refreshable auth hook backed
  by Google Application Default Credentials or another Cloud identity.
  The host selects the project and location. The adapter uses that location
  for the lifetime of the configuration.
- **Design call, 2026-12-02.** Use the stable REST v1 API. The native
  tool protocol can match calls by name and order when Vertex omits IDs.
  Test that behavior in a live tool round trip.
- **Design call, 2026-12-02.** Keep Vertex thought signatures scoped to
  their provider. Send portable history when a host switches providers.
  This follows the shared replay contract. An unfinished tool turn can
  require signatures from the original provider.
- **Design call, 2026-12-02.** Start with `gemini-3.5-flash-lite` for chat and
  `gemini-3.1-flash-image` for image generation. Google closed Vertex access
  to `gemini-3.6-flash` for new projects on November 19, 2026. Its shutdown
  date is January 28, 2027. [Gemini 3.6 Flash availability](https://docs.cloud.google.com/gemini-enterprise-agent-platform/models/gemini/3-6-flash)
- **Design call, 2026-12-02.** Include `vertex` in the registry's default
  feature list, following its convention for included providers. Selecting
  a Vertex model still requires explicit Vertex settings.

### Alternatives considered

- Add a Vertex mode under `google`. It needs fewer registry changes. Its
  single configuration slot serves one backend per registry. It also
  requires a way to distinguish the two backends in stored replay data.
- Add a distinct provider in the existing Google crate. This option adds a
  registry entry, separate catalog specs, and a Vertex transport.
- Add a separate Vertex crate. It gives the Vertex transport a crate
  boundary. Sharing Gemini mapping across crates would add an extraction
  step and a new dependency.
- Build a Vertex dialect in the Chat Completions engine. It can support
  chat and tools through the compatibility endpoint. It requires its own
  thought-signature mapping and a separate native API for Gemini images.
- Add named registry routes for providers with several backends. This can
  handle several Vertex projects. It changes how model IDs select a route
  and expands the configuration contract for every provider.

## Contract owners

- Vertex routes, streaming, replay, and image mapping. [Vertex AI](../docs/protocol/vertex-ai.md)
- Adapter settings and construction. [Provider registry](../docs/protocol/provider-registry.md)
- Adapter boundaries. [Architecture](../docs/architecture.md)
- Model metadata and controls. [Model capabilities](../docs/protocol/model-capabilities.md)
- Stream events and stored replay. [Stream adapters](../docs/protocol/model-stream-adapters.md) · [Conversation parts](../docs/protocol/conversation-parts.md)
- Image generation and editing. [Image generation](../docs/protocol/image-generation.md)
- Credentialed coverage. [Live model API tests](../docs/protocol/live-model-api-tests.md) · [Live image API tests](../docs/protocol/live-image-api-tests.md)

## Milestone 1: Protocol and integration guide

Depends on: none

- [x] Specify the Vertex provider ID, standard publisher routes, Cloud
      project and location inputs, and host-supplied auth. Describe global
      and regional routing. Require an explicit location. Specify the
      typed build error for a configured Vertex provider with no route.
- [x] Specify Vertex stream, replay, error, and image behavior in the
      existing protocol docs. Record the supported model controls from
      Vertex's v1 schema and model pages. List the model and location
      combinations that Google supports.
- [x] Define Vertex credential isolation in the live-test protocols.
      Specify the ignored local suites as the starting coverage if
      CI still needs Vertex credentials.
- [x] Update the workspace README and document setup in the Google and
      registry crate READMEs. Update the adapter description in
      `docs/architecture.md`. Include a local access-token example, a
      production auth hook with a bounded refresh, and Cloud prerequisites.

## Milestone 2: Vertex configuration and streaming

Depends on: 1

- [x] Add a Vertex configuration helper that validates project and location
      and takes the existing `DynJsonHttpAuth`. Build a `ProviderConfig`
      with the `vertex` identity and a publisher resource prefix.
      Derive the host from the location, including Google's distinct hosts
      for global, US, and EU endpoints. A proxy override supplies the
      full request prefix through the existing base URL setting.
- [x] Build Vertex POST requests from the configured prefix
      `/v1/projects/{project}/locations/{location}/publishers/google`
      and the suffix `/models/{model}:streamGenerateContent?alt=sse`.
      Return a typed registry build error if Vertex has no base URL.
      Validate the short model name before dispatch. Keep construction
      free of I/O. Apply the host auth hook and provider timeouts at
      request time.
- [x] Apply Vertex v1 field rules to tools, thought signatures, schemas,
      and thinking controls. Use the documented enum spelling and
      schema fields. Use local IDs to correlate runtime calls and results.
      Preserve the provider's call order and thought signatures.
      Echo upstream call IDs when supplied. Use names and call order when
      Vertex supplies no IDs. Keep local IDs out of Vertex requests.
- [x] Carry the provider ID through finish events, typed errors, and stored
      replay state. Replay Vertex signatures and tool calls on Vertex.
      Follow the shared portable replay rules for history from other
      providers. A history that changes providers mid-turn can lack
      signatures required by Vertex. Return the typed provider error
      if Vertex rejects that history. Document Google's conversation,
      model, and project scope for signatures. Run the existing Google
      version 1 conversion and replay tests against the shared mapping.
      Check that a Google-to-Vertex switch sends portable tool parts
      and keeps Google signatures out of Vertex requests.
- [x] Add offline tests for the request URL and credentials, a streamed tool
      round trip, structured output, and advertised media input. Check
      typed authorization, rate-limit, and model errors. Use the shared
      redaction and origin controls. Map a `MODEL_ARMOR` stop to a
      filtered finish. Check that a stream failure after progress ends
      the call without resubmitting.

## Milestone 3: Registry and chat catalog

Depends on: 2

- [x] Register `vertex` in `Registry::model` and in catalog composition.
      Add Vertex chat specs and custom defaults to the capability matrix
      inputs. Regenerate it with `cargo xtask capability-matrix`.
- [x] Prove that one registry can build Google and Vertex models with the
      same upstream model name and send each to its own endpoint with its
      own credentials. Build with the Vertex feature alone.
- [x] Add Vertex to the offline conformance harness in `ai-testkit`.
      Supply Vertex requests and responses for its model, agent, and
      catalog replay checks. Reuse fixture data where the wire fields
      agree. Keep version 1 conversion coverage on providers with a
      version 1 format. Give the opt-in recorder explicit Vertex project,
      location, and auth inputs. Save a replayable base URL with sanitized
      project data in shared fixtures.
- [x] Extend `cargo xtask smoke-test` to construct a Vertex model with
      placeholder settings. Register Vertex in the existing ignored
      live-model suite with explicit project, location, and Cloud auth.
      Use Vertex-specific environment variables so other live providers
      cannot read the Vertex token. Pass fixture settings in offline tests.

## Milestone 4: Gemini image generation and editing

Depends on: 3

- [x] Add the Vertex image spec and route it through `Registry::image`.
      Regenerate the capability matrix.
      Use `/models/{model}:generateContent` under the same publisher
      resource prefix. Keep inline input and output image bytes in the
      existing `ImageGenerator` contract. Encode Vertex's image format
      in the v1 `responseFormat` array and verify the aspect-ratio values.
- [x] Use the registry's typed unsupported-modality error for Vertex
      video generation.
- [x] Test one image edit end to end with an injected transport. Check the
      Vertex request and the returned image and provider identity. Cover
      typed moderation and missing-image results through the shared mapper.
- [x] Add Vertex image construction to the offline smoke test. Register
      Vertex in the ignored live-image suite and its coverage guards.
      Use the same Vertex-specific environment variables in both suites.
      Document the commands for a local authenticated run.

## Milestone 5: Verification, review, and pull request

Depends on: 4

- [x] Run `cargo test -p ai-models-google -p ai-models-registry --all-features`,
      `cargo test -p ai-models-registry --no-default-features --features vertex`,
      and `cargo xtask check`.
- [x] Run the ignored Vertex model and image probes when Cloud test
      credentials are available. Verify a Vertex v1 tool round trip once
      against the live API. Report any live check that could not run and
      which claims still need live confirmation.
      Live checks require a project, location, and access token. See
      [the Vertex live follow-up](follow-ups/vertex-live-api-ci.md).
- [x] Commit with Conventional Commits and push the branch.
- [x] Review the diff against `origin/main` with the
      `implementation-review` skill. Apply the fix rule, record follow-up
      items as needed, and review once more.
- [x] Correct redirect replay and preserve fixed request fields during
      Cloud project redaction. Check streamed and buffered errors. Record
      the review and gate evidence under `.context/`.
- [ ] Delete this plan as the `plans` skill directs.
- [ ] Open the pull request with the design calls, plan permalink, and any
      follow-up items.

## Post-merge follow-up (non-blocking)

- [ ] Enable the Vertex live-model and live-image CI jobs when a billable
      test project and scoped CI credentials are available. Record this
      as a follow-up before deleting the plan if the jobs are still pending.

## Google Cloud references

- [Vertex v1 streaming REST method](https://docs.cloud.google.com/gemini-enterprise-agent-platform/reference/rest/v1/projects.locations.publishers.models/streamGenerateContent)
- [Vertex v1 buffered REST method](https://docs.cloud.google.com/gemini-enterprise-agent-platform/reference/rest/v1/projects.locations.publishers.models/generateContent)
- [Vertex v1 REST schema](https://aiplatform.googleapis.com/$discovery/rest?version=v1)
- [Endpoint locations and model availability](https://docs.cloud.google.com/gemini-enterprise-agent-platform/resources/locations)
- [Gemini models on Google Cloud](https://docs.cloud.google.com/gemini-enterprise-agent-platform/models/google-models)
- [Google Cloud authentication](https://docs.cloud.google.com/gemini-enterprise-agent-platform/models/start/gcp-auth)
- [Thought signatures and tool replay](https://docs.cloud.google.com/gemini-enterprise-agent-platform/models/thinking/thought-signatures)
- [Vertex function calling](https://docs.cloud.google.com/gemini-enterprise-agent-platform/reference/models/function-calling)
- [Gemini image generation and editing](https://docs.cloud.google.com/gemini-enterprise-agent-platform/models/capabilities/image-generation)
- [Veo video generation and polling](https://docs.cloud.google.com/gemini-enterprise-agent-platform/models/video/generate-videos-from-text)
