# Vertex AI protocol

The `vertex` provider runs Google-published Gemini models in a standard
Google Cloud project. A registry can use `google` and `vertex` at the same
time. Each provider has its own settings, text IDs, and saved replay state.
Both providers use the shared Gemini content format.

## Project settings

- The caller selects a Cloud project and an explicit location.
- The base URL includes
  `/v1/projects/{project}/locations/{location}/publishers/google`.
- A custom base URL supplies the full prefix for the proxy to route.
  It must be an absolute HTTP or HTTPS URL without user information,
  a query, or a fragment.
- The upstream model ID is a short publisher model name. The adapter
  validates it before it sends a request.
- The host supplies an OAuth access token through the authentication hook.
  Requests carry the token in `Authorization: Bearer <token>`.
  Build operations do not load or refresh the token.
- The host enables the Vertex AI API and billing for the project.
  The calling identity needs `aiplatform.endpoints.predict`.

| Location | Standard host |
| --- | --- |
| `global` | `aiplatform.googleapis.com` |
| `us` or `eu` | `aiplatform.{location}.rep.googleapis.com` |
| Cloud region | `{location}-aiplatform.googleapis.com` |

| Catalog text ID | Interface | Documented locations |
| --- | --- | --- |
| `vertex/gemini-3.5-flash-lite` | Model | `global`, `us`, `eu`, `asia-south1` |
| `vertex/gemini-3.1-flash-image` | Image generator | `global`, `us`, `eu` |

## Streaming model calls

- The adapter opens one POST to
  `/models/{model}:streamGenerateContent?alt=sse` under the base URL.
- The [model stream rules](model-stream-adapters.md) apply to text,
  reasoning, tool calls, usage, and finish events. `MODEL_ARMOR` maps to a
  filtered finish. An error after progress ends the stream as interrupted.
- Requests send image and video parts through `inlineData`. Function
  declarations carry the caller's schema in `parametersJsonSchema`.
- A response schema uses an entry in `generationConfig.responseFormat`
  with `text.mimeType` set to `APPLICATION_JSON` and `text.schema` set
  to the caller's schema.
- For the Flash-Lite spec, low, medium, and high effort send the thinking
  levels `MINIMAL`, `MEDIUM`, and `HIGH`. The default effort is low.

## Replay

- The adapter keeps Vertex thought signatures on their original parts.
  It sends those parts back with the tool call or text that they describe.
  Vertex scopes signatures to their conversation, model, and project.
- A native tool-call ID travels with its call and corresponding result
  on the wire. If Vertex omits the ID, the host still receives a stable
  local ID. Vertex matches the responses by name and call order in that case.
- Consecutive results from parallel calls are sent in call order.
- A caller-authored or foreign call uses portable content without a
  wire ID. Vertex does not consume another provider's opaque state.
  Vertex can reject a current-turn call that needs a missing signature.

## Images

- The adapter sends a POST to `/models/{model}:generateContent` under
  the same base URL. It sends the prompt and ordered source images.
- `generationConfig.responseModalities` is `["IMAGE"]`. An explicit
  aspect ratio uses one entry in the `generationConfig.responseFormat`
  array. The entry's `image.aspectRatio` holds the Gemini aspect enum.
- The response returns the first final inline image. The shared
  [image contract](image-generation.md) defines MIME and error behavior.
  Vertex prompt or candidate `MODEL_ARMOR` blocks have the content
  policy kind.

## References

- [Vertex streaming method](https://docs.cloud.google.com/gemini-enterprise-agent-platform/reference/rest/v1/projects.locations.publishers.models/streamGenerateContent)
- [Vertex REST v1 discovery](https://aiplatform.googleapis.com/$discovery/rest?version=v1)
- [Vertex locations](https://docs.cloud.google.com/gemini-enterprise-agent-platform/resources/locations)
- [Gemini 3.5 Flash-Lite](https://docs.cloud.google.com/gemini-enterprise-agent-platform/models/gemini/3-5-flash-lite)
- [Gemini 3.1 Flash Image](https://docs.cloud.google.com/gemini-enterprise-agent-platform/models/gemini/3-1-flash-image)
- [Thought signatures](https://docs.cloud.google.com/gemini-enterprise-agent-platform/models/thinking/thought-signatures)
