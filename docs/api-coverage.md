# API coverage

Last audited on **2026-12-29** against stable Ollama v0.40.26. See
[How the routes are tested](#how-the-routes-are-tested) for what ran on a live server.

This matrix records what the crate implements. It is deliberately not a completeness claim about
the independently evolving [Ollama API](https://docs.ollama.com/api/introduction). A row marked
“implemented” means the listed SDK method constructs the endpoint request and has typed success or
error handling; it does not guarantee that every request field or response variant from every
Ollama server version is modeled.

## Native routes

| Ollama area | HTTP endpoint | Public SDK entry point | Mode | Status |
| --- | --- | --- | --- | --- |
| Health | `GET /` | `OllamaClient::health` | Non-streaming | Implemented |
| Version | `GET /api/version` | `OllamaClient::version` | Non-streaming | Implemented |
| Generate | `POST /api/generate` | `OllamaClient::generate` | Streaming and non-streaming | Implemented |
| Chat | `POST /api/chat` | `OllamaClient::chat` | Streaming and non-streaming | Implemented |
| Embeddings | `POST /api/embed` | `OllamaClient::embed` | Non-streaming; single or batch input | Implemented |
| List models | `GET /api/tags` | `OllamaClient::list_models` | Non-streaming | Implemented |
| Show model | `POST /api/show` | `show_model`, `show_model_verbose` | Non-streaming | Implemented |
| Pull model | `POST /api/pull` | `pull_model`, `pull_model_stream` | Streaming and non-streaming | Implemented |
| Push model | `POST /api/push` | `push_model`, `push_model_stream` | Streaming and non-streaming | Implemented |
| Create model | `POST /api/create` | `create`, `create_stream` | Streaming and non-streaming | Implemented |
| Copy model | `POST /api/copy` | `OllamaClient::copy_model` | Non-streaming | Implemented |
| Delete model | `DELETE /api/delete` | `OllamaClient::delete_model` | Non-streaming | Implemented |
| Running models | `GET /api/ps` | `OllamaClient::list_running_models` | Non-streaming | Implemented |
| Check blob | `HEAD /api/blobs/{digest}` | `OllamaClient::blob_exists` | Non-streaming | Implemented |
| Upload blob | `POST /api/blobs/{digest}` | `OllamaClient::create_blob` | Non-streaming | Implemented |
| Web search | `POST /api/web_search` | `OllamaClient::web_search` | Non-streaming; hosted, needs an API key | Implemented |
| Web fetch | `POST /api/web_fetch` | `OllamaClient::web_fetch` | Non-streaming; hosted, needs an API key | Implemented |
| System One | `POST /v1/systemone` | `OllamaClient::system_one` | Non-streaming; local decision models | Implemented |

`create_model`, `create_model_stream` and `CreateRequest` send a Modelfile, which current servers
refuse. They are deprecated in favor of the structured request.

## Compatible routes

Ollama supports part of the [OpenAI](https://docs.ollama.com/api/openai-compatibility) and
[Anthropic](https://docs.ollama.com/api/anthropic-compatibility) formats. The request types model the
fields that Ollama documents, and their `extra` method sends any other.

| Ollama area | HTTP endpoint | Public SDK entry point | Mode | Status |
| --- | --- | --- | --- | --- |
| Chat completions | `POST /v1/chat/completions` | `openai().chat_completion`, `chat_completion_stream` | Streaming and non-streaming | Implemented |
| Text completions | `POST /v1/completions` | `openai().completion`, `completion_stream` | Streaming and non-streaming | Implemented |
| Embeddings | `POST /v1/embeddings` | `openai().embeddings` | Non-streaming; vectors as numbers | Implemented |
| Models | `GET /v1/models`, `GET /v1/models/{model}` | `openai().models`, `openai().model` | Non-streaming | Implemented |
| Responses | `POST /v1/responses` | `openai().response`, `response_stream` | Streaming and non-streaming; [failures arrive as events](configuration.md#streaming-behavior) | Implemented |
| Speech | `POST /v1/audio/speech` | `openai().speech`, `speech_stream` | Whole or in pieces | Implemented |
| Transcription | `POST /v1/audio/transcriptions` | `openai().transcribe`, `transcribe_stream` | Streaming and non-streaming | Implemented |
| Translation | `POST /v1/audio/translations` | `openai().translate`, `translate_stream` | Streaming and non-streaming | Implemented |
| Messages | `POST /v1/messages` | `anthropic().message`, `message_stream` | Streaming and non-streaming | Implemented |

## Request capabilities

| Capability | SDK surface | Notes |
| --- | --- | --- |
| Generation options | `GenerateBuilder`, `ChatBuilder`, `Options` | Includes temperature, token limit, top-k, top-p, min-p, suffix, truncate, shift, raw mode, keep-alive, images, and lower-level options |
| Thinking | `think`, `Think` | On, off, or a level that the model defines; `ModelInfo::thinking` lists them. Output is in `thinking` |
| Output format | `ResponseFormat` | JSON or a JSON schema |
| Log probabilities | `logprobs`, `top_logprobs` | Per generated token, with alternatives |
| Chat messages | `ChatBuilder`, `ChatMessage` | System, user, assistant, and tool messages, with images |
| Tool calling | `ChatBuilder::tools`, `ChatMessage::tool_result` | Push `response.message` back whole to keep calls, their order and thinking |
| Typed streams | `GenerateStream`, `ChatStream`, `ProgressStream`, `EventStream`, `AudioStream` | See [streaming behavior](configuration.md#streaming-behavior) |
| Batch embeddings | `EmbedRequestBuilder::input`, `dimensions` | Accepts a single string or a collection through `EmbedInput` conversions |
| Model capabilities | `ModelInfo::has_capability`, `ModelInfo::context_length` | From the server's model details |
| Cloud access | `OllamaClient::cloud`, `ClientConfigBuilder::api_key` | Bearer token for `https://ollama.com` or another server |
| Custom headers | `ClientConfigBuilder::header` or `OLLAMA_API_HEADERS` | Applied to SDK HTTP requests; protect secrets stored in headers |

## Partial and intentionally separate surfaces

- `EmbeddingsApi::embed_legacy` models the deprecated `/api/embeddings` route at the lower-level API
  layer, but `OllamaClient` does not provide a convenience method for it.
- `/api/experimental` routes, response compaction, account usage and balance, and debug rendering
  have no methods.
- There is no parser that turns a Modelfile into a `CreateModelRequest`.
- OpenAI embeddings are read as numbers only, not as base64.
- Public request structs may not expose every field added by newer Ollama server versions. Open an
  issue with the endpoint, field, server version, and a minimal payload when a type is missing.

## Behavioral limitations

- `tool_choice` is serialized by the SDK but is not part of the verified native request contract;
  callers must not rely on it to force or prohibit tool selection.
- `ClientConfig::max_retries` and `retry_delay` are retained configuration fields but are not
  consumed by the HTTP client. Requests are attempted once.
- The client's timeout covers a whole request, streams, uploads and downloads included.
- The optional `tracing` feature adds the dependency but the SDK does not currently emit tracing
  spans or events.
- `health()` returns `false` for connection failures and non-success statuses instead of preserving
  the underlying error.

See [Configuration and reliability](configuration.md) for production guidance around these
behaviors.

## How the routes are tested

Every route in the tables above has mock-server tests whose requests and replies are shaped as
Ollama documents them.
[`tests/live_api.rs`](../tests/live_api.rs) also runs in CI on an installed Ollama server with two
small text models. It covers blob upload, model creation, listing, details and deletion, generation
and chat with complete streams, JSON schemas, log probabilities, keep-alive, and the compatible chat,
completion, model, response and message routes.

Neither model thinks, hears, speaks or decides, and the tests publish nothing and hold no API key.
Thinking, tool calls, audio, System One, push, and hosted web search and fetch are therefore tested
only on documented payloads.

## Updating this matrix

When adding or changing an endpoint:

1. Update the corresponding row and its mode.
2. Add or update a compile-tested example when the workflow is user-facing.
3. Add mock-server tests for request paths, serialization, statuses, and response decoding.
4. Update configuration or reliability notes when transport behavior changes.
5. Refresh the audit date only after comparing the matrix with the public client and API modules.
