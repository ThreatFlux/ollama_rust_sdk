# Configuration and reliability

The SDK is local-first, but it can connect to any trusted endpoint that serves Ollama's routes. Configuration controls transport behavior; model availability and capabilities
remain properties of the selected server.

## Client construction

Use an explicit base URL when application configuration already owns endpoint selection:

```rust
use ollama_rust_sdk::OllamaClient;

let client = OllamaClient::new("http://127.0.0.1:11434")?;
# Ok::<(), ollama_rust_sdk::OllamaError>(())
```

Use `from_env()` for deploy-time configuration:

```rust
use ollama_rust_sdk::OllamaClient;

let client = OllamaClient::from_env()?;
# Ok::<(), ollama_rust_sdk::OllamaError>(())
```

For full programmatic control, build `ClientConfig`:

```rust
use std::time::Duration;
use ollama_rust_sdk::{ClientConfig, OllamaClient};

let config = ClientConfig::builder()
    .base_url("https://ollama.example.com")
    .timeout(Duration::from_secs(90))
    .follow_redirects(false)
    .header("Authorization", "Bearer replace-me")
    .build()?;
let client = OllamaClient::with_config(config)?;
# Ok::<(), ollama_rust_sdk::OllamaError>(())
```

Avoid hard-coding credentials as shown in the compact example. Read them from a secret manager or
protected environment variable and keep them out of source control and logs.

## Environment variables

`OllamaClient::from_env()` reads these SDK-specific variables:

| Variable | Meaning | Default or behavior |
| --- | --- | --- |
| `OLLAMA_BASE_URL` | Server origin used for native API calls | `http://127.0.0.1:11434` |
| `OLLAMA_TIMEOUT_SECS` | Whole-request timeout in seconds | `120`; invalid integers return `ConfigError` |
| `OLLAMA_USER_AGENT` | HTTP User-Agent override | `ollama-rust-sdk/<crate-version>`; blank values are ignored |
| `OLLAMA_API_HEADERS` | JSON object of additional HTTP headers | No additional headers |

Example custom headers:

```bash
export OLLAMA_API_HEADERS='{"Authorization":"Bearer replace-me","X-Tenant":"example"}'
```

Header values that are not JSON strings are converted to their JSON representation. Prefer strings
for predictable wire values.

`OLLAMA_MODEL` is used by this repository's quickstart example; it is not read by the SDK itself.

`from_env()` does not read `OLLAMA_API_KEY`, so that a key set for Ollama's cloud never reaches
another server. Connect to the cloud on purpose instead:

```rust,no_run
use ollama_rust_sdk::OllamaClient;

let client = OllamaClient::cloud_from_env()?; // OLLAMA_API_KEY
let client = OllamaClient::cloud("your-api-key")?;
# Ok::<(), ollama_rust_sdk::OllamaError>(())
```

Both use `https://ollama.com` and the default configuration. `ClientConfigBuilder::api_key` adds the
same bearer token to any other configuration. Hosted web search and fetch need such a client. See
[Ollama authentication](https://docs.ollama.com/api/authentication).

## Base URL rules

Pass a server origin, not an API endpoint:

- Use `http://127.0.0.1:11434` for a default local server.
- Use an HTTPS origin such as `https://ollama.example.com` for a protected remote deployment.
- Do not append `/api` or `/v1`; the SDK adds endpoint paths such as `/api/generate`.
- Avoid path-prefixed base URLs. Endpoint paths begin with `/` and replace an existing URL path.

The URL must parse successfully, but construction does not contact the server. Use `health()` or
`version()` for an explicit startup probe.

## Authentication and endpoint trust

The default local URL is plaintext HTTP, and the SDK sends no authentication header unless you add
one. This is appropriate only within a trusted local or private network boundary.

For remote deployments:

- Prefer HTTPS and validate the deployment's certificate and hostname strategy.
- Add the authentication headers required by the server or reverse proxy.
- Treat `OLLAMA_API_HEADERS` as a secret when it contains credentials. Debug output of the client and
  its configuration shows header names only and masks a password in the base URL, an invalid header is reported without its value, and
  `Authorization`, `Proxy-Authorization`, `Cookie` and `X-Api-Key` are marked sensitive for the HTTP
  layer.
- Disable redirects with `follow_redirects(false)` when redirects are not part of the deployment.
- Do not point a credential-bearing client at user-supplied or untrusted base URLs.

## Timeouts, retries, and cancellation

`ClientConfig::timeout` defaults to two minutes and is passed to Reqwest as a whole-request timeout.
Long model loads, pulls, pushes, uploads, generation, and streaming sessions may need a larger value.
Conversely,
latency-sensitive applications should use a shorter workload-specific deadline.

The SDK does **not** currently retry requests. Although `ClientConfig` contains `max_retries` and
`retry_delay`, the HTTP layer does not consume them. `OllamaError::is_retryable()` is only a
classification helper.

If the application adds retries:

- use bounded exponential backoff with jitter;
- honor the application's overall deadline and cancellation signal;
- distinguish connection failures from deterministic 4xx responses;
- avoid blindly retrying model creation, deletion, blob upload, or other mutations; and
- account for duplicate generation work when a response is lost after the server starts processing.

Dropping a request future or stream is the current cancellation mechanism. The crate does not expose
a server-side cancellation endpoint.

## Errors

Most public methods return `ollama_rust_sdk::Result<T>`, whose error type is `OllamaError`.

| Variant | Typical meaning |
| --- | --- |
| `ConfigError`, `UrlError` | Invalid client or endpoint configuration |
| `NetworkError`, `Timeout` | Transport failure or configured deadline exceeded |
| `ServerError` | Non-success HTTP status with a status code and server message |
| `ModelNotFound`, `ModelLoading` | Model-specific availability condition |
| `InvalidResponse`, `JsonError`, `StreamError` | Response or stream could not be decoded |

Some variants are reserved for richer classification and are not produced by every endpoint. Match a
specific variant only when its source method documents that mapping, and retain a fallback arm for
future variants.

`health()` is intentionally different: it returns `Ok(false)` for transport errors and non-success
statuses. Use `version()` or a normal API request when the original error matters.

## Streaming behavior

Native streams carry newline-delimited JSON and the compatible routes server-sent events. Both are
decoded record by record, however the network splits them, with a limit of 8 MiB for one record.
Two of them differ from the rest.

**Speech:** `speech_stream()` is not decoded. Its `AudioStream` passes on raw audio bytes as they
arrive. It has no records and no final one, so only a transport error shows that the audio was cut
short.

**Responses:** `response_stream()` reports a failure as an event. Its final event is
`response.completed`, `response.failed` or `response.incomplete`, and all three arrive as `Ok` items,
because a failed or incomplete response still carries the output so far. Checking for `Err` alone
would accept such a reply, so look at the final event before using the text:

```rust
use futures_util::StreamExt;
use ollama_rust_sdk::{OllamaClient, OllamaError, Result, models::responses::ResponsesRequest};

async fn answer(client: &OllamaClient, request: ResponsesRequest) -> Result<String> {
    let mut events = client.openai().response_stream(request).await?;
    let mut last = None;
    while let Some(event) = events.next().await {
        // Transport errors, and a stream without a final event
        last = Some(event?);
    }
    // The final event, which tells whether the text can be used
    let last = last.unwrap_or_default();
    let Some(response) = last.response else {
        return Err(OllamaError::InvalidResponse("no response in the final event".to_string()));
    };
    match last.event_type.as_str() {
        "response.completed" => Ok(response.output_text()),
        "response.incomplete" => Err(OllamaError::StreamError(format!(
            "the reply is incomplete: {:?}",
            response.incomplete_details
        ))),
        _ => Err(OllamaError::StreamError(format!("the reply failed: {:?}", response.error))),
    }
}
```

A response that was not streamed has the same outcome in its `status`, which is `completed`, `failed`
or `incomplete`.

For all other streams, and up to its final event also for `response_stream()`:

- A request that the server refuses fails before the stream starts, with the server's message.
- An error that the server reports later arrives as a `StreamError` item, and the stream ends.
- A stream that closes before its final record also ends with a `StreamError`, so a lost connection
  never passes for a complete reply.
- `collect_response()` joins content, thinking, tool calls and log probabilities of all chunks.
- `ProgressStream::wait()` follows a creation or push to its end, which must report success. Without
  progress updates, `create`, `push_model` and `pull_model` also succeed only on that status.

A web search that the messages route ran by itself can fail while the reply succeeds. The reply then
holds a `web_search_tool_result` block, a `ContentBlock::Other`, whose content has the type
`web_search_tool_result_error`.

A reply that reached its token limit is no error on any route. The native routes say so with the
`done_reason` `length`, chat completions and completions with the `finish_reason` `length`, and
messages with the `stop_reason` `max_tokens`. Ollama 0.40 reports it as `completed` on the Responses
route, so compare `usage.output_tokens` with the limit there. Transcriptions and translations, whose
limit the server sets, don't report it at all.

Applications should handle an error item after a stream was created, and stop consuming when their
own deadline or cancellation signal fires.

## Keeping models loaded

| Value | Sent as | Effect |
| --- | --- | --- |
| No `keep_alive` | Nothing | The server's default, five minutes unless it was configured |
| `KeepAlive::Seconds(n)`, `Duration("10m")` | `n`, `"10m"` | Expires that long after the request |
| `KeepAlive::Never` | `0` | Unloads after the request |
| `KeepAlive::Forever` | `-1` | Never expires |

Whatever the value, the server may unload an idle model earlier to make room for another one.

## Cargo features and TLS

The default `tls` feature enables Reqwest's Rustls integration and the optional direct `rustls`
dependency. Reqwest's own default features are not disabled, so this feature is not currently an
exclusive TLS-backend switch.

The optional `tracing` feature makes the dependency available but the SDK does not currently emit
tracing spans or events. Instrument application call sites until native SDK instrumentation is added.

## Production checklist

- Pin the SDK to a release tag or commit.
- Set an explicit, trusted base URL.
- Use HTTPS and authentication for remote endpoints.
- Choose timeouts per workload and add bounded caller-managed retries only where safe.
- Apply concurrency and resource limits around generation and model-management work.
- Validate streaming through every proxy or load balancer in the request path.
- Record the Ollama server version alongside failures and compatibility reports.
- Keep model names configurable instead of compiling deployment-specific names into the application.
