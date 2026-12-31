# SDK feature audit

First audited on 2026-10-04 against Ollama v0.35.1, and again on **2026-12-29** against
[v0.40.26](https://github.com/ollama/ollama/releases/tag/v0.40.26). Every gap of the first audit is
closed, apart from those listed under [Still open](#still-open). The
[coverage matrix](api-coverage.md) describes the resulting public surface.

## Evidence

The audit compared the public client, builders, models, HTTP transport and stream decoders with the
official [OpenAPI schema](https://docs.ollama.com/openapi.yaml), the API guides and the source of
the server at the release tag. The source was needed because the schema does not cover every field
and stream event.

The changes were tested in two ways:

- **Documented payloads:** the changed and added routes have mock-server tests whose requests and
  replies are shaped as Ollama documents or sends them. For the legacy `/api/embeddings` route, only
  reading the reply is tested.
- **Live server:** [`tests/live_api.rs`](../tests/live_api.rs) runs in CI on an installed Ollama
  server with two small text models. The table names what it covers.

Neither model thinks, hears, speaks or decides, and the tests publish nothing and hold no API key.
So thinking, audio, System One, push, and hosted web search and fetch were tested only on documented
payloads.

## Closed gaps

| Gap | What the SDK does now | Live |
| --- | --- | --- |
| Blob upload used PUT and two content types | Sends POST with one content type, and refuses a digest that would change the path | Yes |
| Creation sent an obsolete Modelfile | `create` and `create_stream` send a `CreateModelRequest`; the old methods are deprecated | Yes |
| Streams were decoded per network chunk | One bounded decoder reads whole records and reports errors, early ends and oversized records | Complete streams |
| Collected tool calls were lost | `collect_response` keeps the calls of every chunk, in order | No |
| `KeepAlive::Never` kept the model loaded | Sends `0`; the new `Forever` sends `-1` | Yes |
| No JSON schema output | `ResponseFormat::Schema` | Yes |
| No thinking controls or output | `think`, `thinking` and `ModelInfo::thinking` | No |
| Tool replay lost names, order and thinking | `ChatMessage` and `FunctionCall` keep them; `ChatMessage::tool_result` names the tool | No |
| Missing generation controls and metadata | Suffix, truncate, shift, min-p, log probabilities, times, stop reasons, cached tokens | Log probabilities |
| No embedding dimensions | `EmbedRequestBuilder::dimensions` | No |
| No push | `push_model`, `push_model_stream` | No |
| Model details were dropped | Capabilities, context length, metadata, licenses, voices, and verbose details | Capabilities and context length |
| Operations without progress took any reply for success | `create`, `push_model` and `pull_model` need the `success` status | Creation |
| Legacy embedding replies failed to decode | A reply without a model is accepted | No |
| `version` returned error bodies as versions | Checks the status first | No |
| Debug output showed credentials | Header values are hidden and credential headers marked sensitive | No |
| No cloud configuration | `OllamaClient::cloud`, `cloud_from_env`, `ClientConfigBuilder::api_key` | No |
| No hosted web search and fetch | `web_search`, `web_fetch` | No |
| No System One | `system_one`, with questions and answers in order | No |
| No OpenAI-compatible routes | `openai()` with chat, completions, embeddings, models and responses | All but embeddings |
| No audio | `openai()` with speech, transcription and translation | No |
| No Anthropic-compatible route | `anthropic()` with messages | Yes |

## Still open

- **Retries:** `max_retries` and `retry_delay` have no effect. A design must say which operations and
  failures qualify, respect cancellation and deadlines, and never replay a model change or a stream
  whose output already reached the caller.
- **Tracing:** the optional feature adds a dependency but emits nothing. Credentials, prompts,
  generated content and tool arguments should stay out of spans by default.
- **`tool_choice`:** the native chat request does not define it, so the server ignores it. The field
  stays for compatibility and promises nothing.
- **`health()`:** returns `false` for every failure, as documented. A method that keeps the error
  would be an addition.
- **Experimental and account routes:** the `/api/experimental` web proxies of a local server, response
  compaction, and cloud usage and balance have no methods.
- **Modelfiles:** there is no parser that turns a Modelfile into a `CreateModelRequest`.

## Acceptance criteria for further work

Each change must update the coverage matrix, configuration notes where relevant, examples and
changelog. Run `make ci-local`, the documentation contract, required feature configurations and the
documented MSRV. Check semver and package contents when public models or modules change, and inspect
hosted results on the pushed commit. Keep publication as a dry run unless separately authorized.

Use mocked requests and controlled byte streams for ordinary tests. A live run must record the server
version and model, and tell skipped cases apart from successful ones.
