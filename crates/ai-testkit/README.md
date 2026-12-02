# ai-testkit

`ai-testkit` records the behavior of this workspace's chat adapters.
Use it for offline conformance tests and explicit provider stream recording.
Product libraries do not depend on this crate.

## Responsibilities

- Build the same six model scenarios for each chat provider.
- Store sanitized HTTP exchanges with their source, the text id of the model
  spec, the request effort, and optional provider base URL.
- Run production adapters against ordered replay transports.
- Compare every sanitized outbound request with its recorded exchange.
- Snapshot the ordered model events of each scenario, then its folded
  response or typed error, without provider credentials.
- Run text turns and tool loops through `Agent::run`, and snapshot the
  outcome and appended messages.
- Check native replay for every supported catalog effort that needs it.
- Prove that a stored version 1 tool loop, read through the composed
  provider converters, still sends each recorded continuation request.

## What This Crate Does

The providers are Anthropic, OpenAI, Google Gemini, Vertex AI, DeepSeek,
Kimi, Qwen, MiniMax, and xAI. The runner records every event of `Model::stream`
and folds the events with the fold of `Model::complete`. xAI uses its
synchronous path. No scenario uses a video adapter.

Each provider starts with its first chat spec. The tool loop uses the first
spec whose default can think, when the catalog has one. That default is an
effort above disabled, or the provider default. Each request of a scenario
carries the effort of its recording. A recording without an effort runs at
the default of the spec.
`ProviderModelFactory` builds models through `ai-models-registry` with the
injected HTTP client and `ProviderConfig`. Its `ModelFactory` input accepts
that config. `Provider::catalog` filters the registry's combined catalog to
the selected provider's chat specs. Provider crates retain their public
constructors. `Provider::auth` also remains available for injected auth fixtures.
The scenarios are:

| Filename stem | Request and expected exercise |
| --- | --- |
| `text_turn` | One short text turn. |
| `tool_loop` | A tool call with thinking enabled, then a tool result and final answer. |
| `schema_call` | A response schema with one required boolean field. |
| `image_input` | A text prompt and a valid 32 by 32 base64 PNG. |
| `rate_limit` | A synthetic HTTP 429 opening failure. |
| `stream_cut` | A transport failure after the first progress events. |
| `agent_tool_loop` | An agent executes the tool call and continues with its output envelope. |

The model-level `tool_loop` builds its second request by hand. It appends
the assistant parts with their provider state, raw tool results, and an
extra user prompt. It changes the tool choice to `none`.
The runner stops at the first model error and stores its shared `ErrorCore`
and earlier failed attempts. It sanitizes every diagnostic and identity field.
It does not retry or change provider behavior.

Replay compares the method, URL, sanitized body, and all recorded headers.
It also checks for missing or extra requests.
A mismatch names the provider, scenario, and zero-based exchange index.
It shows both requests as pretty JSON.

Agent conformance uses `text_turn` and `agent_tool_loop` for all nine
providers. Text turns reuse the model recordings. Agent tool loops have
separate synthetic recordings. The agent keeps the original tool choice,
appends the tool output envelope, and adds no user message. Each agent
snapshot shows the completed outcome and the messages that the turn
appended, including provider state. The agent runs use the same request
comparison as the model runner. A missing model or agent recording fails
conformance instead of skipping that case.

One parameterized replay test traverses the registry catalogs. It selects
each supported effort for which the spec declares a replay need. It builds
the adapter through `Registry` and plays the two raw responses from that
provider's `tool_loop` recording. The continuation carries the first
response's complete assistant message. Its ordered native assistant items
must match the recorded continuation, including signatures, encrypted
reasoning, phases, native call fields, and reasoning details where present.
The response-only transport permits different model ids and effort controls.
It changes no recorded request and needs no file for each spec.

Recordings live at `recordings/<provider>/<scenario>.json`.
Each JSON file has `source`, `catalog_model_id`, an optional `effort`, and
`exchanges` fields. It can also have an optional `base_url` field.
Replay applies that URL to `ProviderConfig`, including its path prefix.
A trailing slash changes no endpoint. A file without `base_url` uses the
provider default if one exists. Vertex requires a base URL. The recorder
keeps the resolved Vertex host and location, and replaces the project path
with `vertex-test`. It removes project references from captured diagnostics,
assistant text, and tool arguments. It also removes credentials before it
writes the file.
`catalog_model_id` holds the `provider/model` text id of
the spec, such as `anthropic/claude-sonnet-5`. The replay runner finds that
text id in a combined catalog of the provider's chat specs.
`source` is `synthetic` for hand-built fixtures and `recorded` for live runs.
The set contains 54 model recording files and nine agent tool-loop files.
All 63 files are synthetic.
Each synthetic success payload follows the provider's documented response
to the adapter's real request.
DeepSeek and the first Qwen spec reject image input before transport.
Their image recordings therefore contain no HTTP exchanges.

File snapshots live under `tests/_tests_/snapshots/`.
Model snapshots show the event sequence of a scenario, then its folded
response or its error. They preserve successful responses and remaining
defects. The schema scenarios show text deltas, because a call with a
response schema emits text deltas like any other call.
The events in the snapshots show the provider state of each part. The second
recorded Anthropic and Google tool requests replay the signed thinking blocks
and thought signatures in their original order. The Vertex model and agent
tool loops record a signed tool call without an upstream ID. Their
continuations send the tool name and signature. Anthropic requests use the
max output of the spec.
Rate-limit errors keep the provider message in the shared error core.
Synthetic fixtures can be refreshed offline by wrapping their replay transport
with the recording transport and running the production adapter. This keeps
`source: "synthetic"` and does not prove live provider acceptance.

To build an `agent_tool_loop` recording offline:

1. Load the provider's `tool_loop` recording as the replay source.
2. Wrap its replay transport with a recording transport and build the
   adapter through the registry.
3. Run `Agent::run` with the tool-loop prompt, recorded effort, and a
   `lookup` tool that returns `{"value":7}`.
4. Save the captured exchanges as `agent_tool_loop.json` with
   `source: "synthetic"`. Keep the original model id and base URL.
5. Review both requests and confirm that both responses match the source.
   Check the assistant replay state and the tool output envelope.
   Confirm that the continuation adds no user prompt.

The legacy conversion test reads one stored version 1 assistant message for
each provider with that format from `tests/fixtures/version1/`. It reads
the message through a converter from the registry. It replays the `tool_loop`
recording with that converted message as the assistant message of the second
step. Every outbound request must match its recorded exchange.

Mixed version 1 request regressions use the real adapters with an in-memory
transport. They check native content with only its converter and with all
converters installed. They cover repeated text, native block order, calls
without portable entries, repeated native calls, and OpenAI item order when
a full native item comes first. The recorded requests stay unchanged.
MiniMax regressions check that only the first version 1 reasoning item and
its details reach the request, through conversion and plain serde reads.

The rate-limit fixtures use these official error references.
Messages and request ids are synthetic examples, without account details.

| Provider | Error reference |
| --- | --- |
| Anthropic | [Error shapes and rate limits](https://platform.claude.com/docs/en/api/errors) |
| OpenAI | [Error codes](https://developers.openai.com/api/docs/guides/error-codes) |
| Google | [Gemini troubleshooting](https://ai.google.dev/gemini-api/docs/troubleshooting) |
| Vertex AI | [API errors](https://cloud.google.com/vertex-ai/generative-ai/docs/model-reference/api-errors) |
| DeepSeek | [Error codes](https://api-docs.deepseek.com/quick_start/error_codes/) |
| Kimi | [Common error codes](https://platform.kimi.ai/docs/api/errors) |
| Qwen | [Model Studio error codes](https://www.alibabacloud.com/help/en/model-studio/error-code) |
| MiniMax | [Error codes](https://platform.minimax.io/docs/api-reference/errorcode) |
| xAI | [Debugging errors](https://docs.x.ai/developers/debugging) |

## Quick Start

```sh
# Offline. Requires no provider key or network calls.
cargo test -p ai-testkit

# Billable. Set RECORD_API_KEY in your shell before this command.
cargo xtask record-streams --provider openai

# Billable. See the xtask recorder setup for the Vertex settings.
cargo xtask record-streams --provider vertex
```

The recorder runs text, tool, schema, and image scenarios sequentially.
It replaces only those four files for the selected provider.
It records rejected scenarios too and reports their count.
It makes at most five model calls and never retries a billable call.
Provider rejection can reduce the number of HTTP exchanges.
Rate-limit and stream-cut fixtures remain synthetic.
The live recorder does not write `agent_tool_loop` files.

The `Record provider streams` workflow runs on manual dispatch from the
default branch, or when a same-repository pull request gets the
`record-provider-streams` label. It runs providers one at a time and uploads
their four success-scenario files as artifacts. It never commits them.
The user downloads and reviews those files before adding them to a branch.
Neither the recorder nor this workflow runs during `cargo xtask check`.

## Development

```sh
cargo build -p ai-testkit
cargo test -p ai-testkit
cargo clippy -p ai-testkit --all-targets --all-features

# Generate an intentional snapshot update, then read every changed .snap file.
INSTA_UPDATE=always cargo test -p ai-testkit --test conformance
```

Snapshots describe the supplied recordings. A synthetic two-turn success
does not prove that the live provider accepts the replay state.
Recorded SSE events contain only the events consumed by the adapter.
See `json-http` for the transport boundary's status and failure limits.

### Key Code

- `src/scenario.rs` builds the first request and the tool follow-up request.
- `src/provider.rs` selects chat specs, resolves stored text ids, and constructs
  registry adapters from specs and provider config through `ModelFactory`.
- `src/storage.rs` defines `ScenarioRecording`, `RecordingStorage`, and its JSON
  filesystem implementation.
- `src/runner.rs` implements `ConformanceRunner` and the shared request comparison.
- `src/event_snapshot.rs` captures typed, sanitized model events for snapshots.
- `src/outcome.rs` defines the event sequences and response or error results.
- `tests/_tests_/conformance_tests.rs` snapshots all 54 model scenario pairs.
- `tests/_tests_/agent_conformance_tests.rs` compares agent requests and snapshots
  outcomes and appended messages for all 18 agent scenario pairs.
- `tests/_tests_/agent_support.rs` builds registry adapters and executes agent turns.
- `tests/_tests_/replay_need_tests.rs` checks replay for every required catalog effort.
- `tests/_tests_/replay_support.rs` plays recorded responses and selects native
  assistant wire items for comparison.
- `tests/_tests_/legacy_conversion_tests.rs` replays converted version 1 tool
  loops from `tests/fixtures/version1/`.
- `tests/_tests_/mixed_native_replay_tests.rs` checks mixed version 1 native
  requests and the reverse OpenAI item order.
- `tests/_tests_/minimax_legacy_replay_tests.rs` checks first-item reasoning
  replay through both version 1 read paths.
- `recordings/` holds the sanitized exchange files.

### Related Docs

- [Architecture](../../docs/architecture.md)
- [Model capabilities](../../docs/protocol/model-capabilities.md)
- [json-http](../json-http/README.md)
- [xtask recorder](../../xtask/README.md)
- [Model stream](../../docs/protocol/model-stream.md)
- [Model policies](../../docs/protocol/model-policies.md)
- [Conversation parts](../../docs/protocol/conversation-parts.md)
- [Provider registry](../../docs/protocol/provider-registry.md)
- [Agent loop](../../docs/protocol/agent-loop.md)
- [Tool output management](../../docs/protocol/tool-output-management.md)
