# Ollama Rust SDK

[![crates.io](https://img.shields.io/crates/v/ollama_rust_sdk.svg)](https://crates.io/crates/ollama_rust_sdk)
[![Documentation](https://img.shields.io/badge/docs-GitHub%20Pages-blue)](https://threatflux.github.io/ollama_rust_sdk/)
[![CI](https://github.com/ThreatFlux/ollama_rust_sdk/actions/workflows/ci.yml/badge.svg)](https://github.com/ThreatFlux/ollama_rust_sdk/actions/workflows/ci.yml)
[![MSRV](https://img.shields.io/badge/MSRV-1.97.1-blue.svg)](Cargo.toml)
[![License](https://img.shields.io/github/license/ThreatFlux/ollama_rust_sdk)](LICENSE)

An async, type-safe Rust client and CLI for the Ollama API, with builders for generation and
chat, typed embeddings, streaming responses, model management, web search, decisions, audio, and the
OpenAI and Anthropic compatible routes.

> [!NOTE]
> This is a community-maintained project. It is not affiliated with, endorsed by, or maintained
> by Ollama. The project is pre-1.0, so a minor release can break the API; the
> [changelog](docs/CHANGELOG.md) says how to migrate.

[API documentation](https://threatflux.github.io/ollama_rust_sdk/) · [Guides](docs/) ·
[Examples](examples/) · [API coverage](docs/api-coverage.md) ·
[Configuration](docs/configuration.md) · [Architecture](docs/ARCHITECTURE.md) ·
[Changelog](docs/CHANGELOG.md) · [Security](SECURITY.md)

## Why this SDK?

- **Ergonomic requests:** builder APIs cover generation, chat, thinking, JSON schemas, tools, and
  embeddings.
- **Typed streaming:** chat and generation return `Stream` implementations with typed chunks and
  SDK errors.
- **Local-first configuration:** connect to a local Ollama server by default or configure a trusted
  remote endpoint and headers.
- **Operational APIs:** inspect server health, version, and model capabilities, manage models, and
  work with model blobs.

The Ollama API evolves independently from this crate. Use the dated
[coverage matrix](docs/api-coverage.md) for the exact implemented surface instead of assuming that
every Ollama endpoint is available.

## Quick start

### Requirements

- Rust **1.97.1** or newer (the minimum supported Rust version, or MSRV)
- A running [Ollama server](https://docs.ollama.com/quickstart)
- A completion model on that server; `ollama ls` lists the installed models, and
  `ollama show your-installed-model` lists the capabilities of one. Both read the server from
  `OLLAMA_HOST`, not from the SDK's `OLLAMA_BASE_URL`, so set it when the server is remote
- Tokio with its macros and multithreaded runtime enabled

### Install

Add the latest release from [crates.io](https://crates.io/crates/ollama_rust_sdk):

```bash
cargo add ollama_rust_sdk
cargo add tokio --features macros,rt-multi-thread
```

To depend on an audited commit instead, replace the first command with:

```bash
export OLLAMA_RUST_SDK_REV="replace-with-a-full-commit-sha"
cargo add ollama_rust_sdk --git https://github.com/ThreatFlux/ollama_rust_sdk.git --rev "$OLLAMA_RUST_SDK_REV"
```

To test unreleased `main`, replace the first command with:

```bash
cargo add ollama_rust_sdk --git https://github.com/ThreatFlux/ollama_rust_sdk.git --branch main
```

### Generate text

Choose an installed model that has the `completion` capability; an embedding-only model can't generate
text. The base URL can be omitted for a local server:

```bash
export OLLAMA_MODEL="your-installed-model"
export OLLAMA_BASE_URL="http://127.0.0.1:11434"
```

PowerShell users can use `$Env:OLLAMA_MODEL = "your-installed-model"`.

Create `src/main.rs`:

<!-- BEGIN QUICKSTART -->
```rust
use ollama_rust_sdk::OllamaClient;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = OllamaClient::from_env()?;
    let model = std::env::var("OLLAMA_MODEL")?;

    let response = client
        .generate()
        .model(model)
        .prompt("Explain Rust's ownership model in one concise sentence.")
        .send()
        .await?;

    println!("{}", response.response);
    Ok(())
}
```
<!-- END QUICKSTART -->

Run it:

```bash
cargo run
```

The complete source is kept in [`examples/quickstart.rs`](examples/quickstart.rs) and compiled by
documentation CI.

## API coverage

This is an implementation summary, not a claim of complete Ollama API coverage.

| Area | Implemented surface | Start here |
| --- | --- | --- |
| Server | Health and version | `OllamaClient::health`, `OllamaClient::version` |
| Generation | Non-streaming and streaming generation | [`quickstart.rs`](examples/quickstart.rs) |
| Chat and tools | Non-streaming and streaming chat; tool calls and their replay | [`streaming_chat.rs`](examples/streaming_chat.rs), [`tool_calling.rs`](examples/tool_calling.rs) |
| Output control | Thinking, JSON schemas, log probabilities | [`thinking.rs`](examples/thinking.rs), [`structured_output.rs`](examples/structured_output.rs) |
| Embeddings | Single and batch input through `/api/embed` | [`embeddings.rs`](examples/embeddings.rs) |
| Models | List, show, pull, push, create, copy, delete, and list running models | [`create_model.rs`](examples/create_model.rs) |
| Blobs | Check and upload blobs | `OllamaClient::blob_exists`, `OllamaClient::create_blob` |
| Web | Hosted search and fetch, with an API key | [`web_search.rs`](examples/web_search.rs) |
| Decisions | System One questions and answers | [`decisions.rs`](examples/decisions.rs) |
| OpenAI compatibility | Chat, text completions, embeddings, models, responses | `OllamaClient::openai`, [`compatible_routes.rs`](examples/compatible_routes.rs) |
| Audio | Speech, transcription, translation | [`audio.rs`](examples/audio.rs) |
| Anthropic compatibility | Messages | `OllamaClient::anthropic`, [`compatible_routes.rs`](examples/compatible_routes.rs) |

See [API coverage](docs/api-coverage.md) for endpoint mappings, streaming details, and known gaps.
The compatible routes follow Ollama's own partial support for the
[OpenAI](https://docs.ollama.com/api/openai-compatibility) and
[Anthropic](https://docs.ollama.com/api/anthropic-compatibility) formats. Prefer the native methods
for new code.

## Common examples

| Goal | Example | Command |
| --- | --- | --- |
| Make a minimal generation request | [`quickstart.rs`](examples/quickstart.rs) | `cargo run --example quickstart` |
| Generate text and inspect timings | [`basic_generation.rs`](examples/basic_generation.rs) | `cargo run --example basic_generation` |
| Stream a chat response | [`streaming_chat.rs`](examples/streaming_chat.rs) | `cargo run --example streaming_chat` |
| Create and compare embeddings | [`embeddings.rs`](examples/embeddings.rs) | `cargo run --example embeddings` |
| Read a reply into a type | [`structured_output.rs`](examples/structured_output.rs) | `cargo run --example structured_output` |
| Show what a model thinks | [`thinking.rs`](examples/thinking.rs) | `cargo run --example thinking` |
| Complete a tool-calling loop | [`tool_calling.rs`](examples/tool_calling.rs) | `cargo run --example tool_calling` |
| Stream a tool-calling loop | [`streaming_tools_advanced.rs`](examples/streaming_tools_advanced.rs) | `cargo run --example streaming_tools_advanced` |
| Run tools concurrently | [`parallel_tools.rs`](examples/parallel_tools.rs) | `cargo run --example parallel_tools` |
| Create and delete a model | [`create_model.rs`](examples/create_model.rs) | `cargo run --example create_model` |
| Search the web | [`web_search.rs`](examples/web_search.rs) | `cargo run --example web_search` |
| Ask a decision model | [`decisions.rs`](examples/decisions.rs) | `cargo run --example decisions` |
| Transcribe a recording | [`audio.rs`](examples/audio.rs) | `OLLAMA_MODEL=gemma4:e2b AUDIO_FILE=recording.wav cargo run --example audio` |
| Use the compatible routes | [`compatible_routes.rs`](examples/compatible_routes.rs) | `cargo run --example compatible_routes` |

Examples make live network requests and may require a model with specific capabilities. Some take the
model from `OLLAMA_MODEL`. Read the example source, and update its model name for your Ollama
installation where it has one, before running it.

## CLI

The crate includes the `ollama-cli` binary:

```bash
cargo install --locked ollama_rust_sdk

# List models known to the configured server
ollama-cli models list

# Generate text with a selected model
ollama-cli generate --model "$OLLAMA_MODEL" "Why is the sky blue?"

# Start an interactive chat
ollama-cli chat --model "$OLLAMA_MODEL"
```

Run `ollama-cli --help` for the complete command list. The CLI defaults to `http://localhost:11434`
and does not read `OLLAMA_BASE_URL`; pass `--url` before the command to select another server.

[GitHub Releases](https://github.com/ThreatFlux/ollama_rust_sdk/releases) has prebuilt binaries with
SHA-256 files, and `ghcr.io/threatflux/ollama_rust_sdk` has a container image whose entrypoint is the
CLI.

## Cargo features

| Feature | Default | What it enables |
| --- | --- | --- |
| `default` | Yes | Enables the `tls` feature |
| `tls` | Yes | Enables Reqwest's Rustls integration and the optional `rustls` dependency |
| `tracing` | No | Makes the optional `tracing` dependency available; the SDK does not yet emit tracing events |

Because Reqwest's default features remain enabled, `tls` is not currently a mutually exclusive TLS
backend selector. Test `--no-default-features` in your own dependency graph before relying on a
reduced feature set.

## Configuration and reliability

- `OllamaClient::from_env()` defaults to `http://127.0.0.1:11434` and a two-minute timeout.
- `OLLAMA_BASE_URL` should be a server origin such as `https://ollama.example.com`, without an
  `/api` suffix. API paths are added by the SDK.
- The default local endpoint uses plaintext HTTP and the client sends no authentication header.
  Only connect to endpoints you trust; add authentication headers when required by your server.
- `OllamaClient::cloud(key)` and `cloud_from_env()` connect to `https://ollama.com` with an API key,
  which the latter reads from `OLLAMA_API_KEY`. `from_env()` never sends that key.
- `OLLAMA_API_HEADERS` can contain credentials. Keep it out of source control. Debug output of the
  client and its configuration hides header values.
- The client enforces a request timeout, but does **not** currently perform automatic retries.
  `max_retries` and `retry_delay` are stored configuration values only.
- `OllamaError::is_retryable()` classifies selected failures; callers still own backoff, retry
  limits, cancellation, and mutation safety.

See [Configuration and reliability](docs/configuration.md) for all environment variables, custom
configuration, error behavior, streaming caveats, and production guidance.

## Development

Development uses the Rust toolchain pinned in [`rust-toolchain.toml`](rust-toolchain.toml); the
consumer MSRV is **1.97.1**.
The documentation contract requires Python 3.11 or newer.
Install the pinned tools with `make dev-setup`, and run `make ci-local` before pushing.

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
# Some tests use an Ollama server on localhost when one is running; see tests/README.md
env -u TEST_MODEL cargo test --locked --all-features
cargo doc --locked --all-features --no-deps
python3 scripts/check_docs.py
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for the full development workflow.

## Support and security

- Use [GitHub Issues](https://github.com/ThreatFlux/ollama_rust_sdk/issues) for reproducible SDK
  bugs and feature requests.
- Follow [SECURITY.md](SECURITY.md) to report vulnerabilities privately; do not open a public
  security issue.
- Ollama installation, model, account, and service questions belong with the
  [Ollama documentation](https://docs.ollama.com/).

## License

Licensed under the [MIT License](LICENSE).
