# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

Versions without an entry below are listed on the
[GitHub Releases page](https://github.com/ThreatFlux/ollama_rust_sdk/releases).

## [Unreleased]

### Changed

- The release automation proposes the next minor version for a breaking change while the major
  version is zero. It proposed 1.0.0.

## [0.3.0] - 2027-01-01

These changes extend public types, which can break code that builds or matches them. See
[Migration](#migration-to-030).

### Added

- `OllamaClient::create` and `create_stream` with `CreateModelRequest`, which creates a model from
  another one or from uploaded files. `ProgressStream` and `ProgressUpdate` report progress.
- `push_model` and `push_model_stream`.
- `think` on generation and chat requests, `thinking` in their replies, and `Think`.
- `ResponseFormat::Schema`, for output that matches a JSON schema.
- `suffix`, `truncate`, `shift`, `min_p`, `logprobs` and `top_logprobs` on requests, and creation time,
  stop reason, cached prompt tokens and log probabilities in replies.
- `dimensions` for embeddings.
- `ChatMessage::tool_result`, `ChatMessage::tool_name` and `FunctionCall::index`, to replay tool calls.
- Capabilities, thinking controls, metadata, licenses and voices in `ModelInfo`,
  `ModelInfo::has_capability` and `context_length`, `show_model_verbose`, and the context length of
  running models. `ollama-cli models show` prints the capabilities and context length.
- `KeepAlive::Forever`.
- `OllamaClient::cloud`, `OllamaClient::cloud_from_env` and `ClientConfigBuilder::api_key`.
- `web_search` and `web_fetch`, through Ollama's hosted API.
- `system_one`, which asks decision models typed questions.
- `OllamaClient::openai` for the OpenAI-compatible chat, text completion, embedding, model, response,
  speech, transcription and translation routes. It turns on Reqwest's `multipart` feature.
- `OllamaClient::anthropic` for the Anthropic-compatible messages route.
- Live API tests in the "Ollama Integration Tests" workflow, and seven examples.

### Changed

- `KeepAlive::Never` unloads the model after the request. It used to select the server's default.
- `pull_model` and the deprecated `create_model` fail unless the server reports success, and wait for it
  when they stream.
- Streams that end before their final record, or that carry an error object, end with a
  `StreamError`. They used to end silently or with an `InvalidResponse`.
- A deadline that passes while a successful reply or a stream is read is a `Timeout`, as it was before
  the headers. It used to be a `StreamError`, `InvalidResponse` or `NetworkError`. When the server had
  already answered with an error status, that status is reported, as before.
- `PullProgress::is_complete` is true only for the final `success`, no longer after each layer.
- `create_blob` and `blob_exists` refuse a digest with characters that no digest has, such as `/` or `?`.
- A header set on a request takes precedence over a configured one, and each is sent once.
- Debug output of `ClientConfig`, its builder and `OllamaClient` hides header values.
- `prompt_eval_rate` leaves out the prompt tokens that came from the cache.
- Show, pull and delete requests name the model in `model` instead of the deprecated `name`. The Rust
  fields keep their names.

### Deprecated

- `create_model`, `create_model_stream` and `CreateRequest`. Current servers refuse a Modelfile.

### Fixed

- Blob uploads use POST and a single content type. PUT never reached a current server.
- Streams no longer lose records, fail or garble text when a network chunk splits a record or holds
  several.
- `collect_response` keeps tool calls that arrive before the final message.
- `version` reports an error status instead of returning the error body.
- Legacy embedding replies without a model are read.

### Migration to 0.3.0

- **Struct literals:** `ChatMessage`, `ChatRequest`, `ChatResponse`, `GenerateRequest`,
  `GenerateResponse`, `EmbedRequest`, `Options`, `FunctionCall`, `Model`, `ModelInfo` and
  `RunningModel` have new fields. Use the builders and constructors, or end a literal with
  `..Default::default()` where the type has a default.
- **Matches:** `KeepAlive` and `ResponseFormat` have new variants and may get more. Add a `_` arm.
- **Model creation:** replace `create_model(name, modelfile)` with
  `create(CreateModelRequest::new(name).from_model(source))`, and set the system prompt, template and
  parameters with its other methods.
- **Keep-alive:** where `KeepAlive::Never` was meant to select the server's default, leave the setting
  out.

## [0.2.2] - 2026-12-26

### Changed

- Updated direct dependencies to their latest stable releases (tokio 1.55.0, serde 1.0.230,
  thiserror 2.0.24, uuid 1.30.0, rustls 0.23.49, tracing 0.1.45, jiff 1.1.1, env_logger 0.11.13)
  and refreshed the lockfile within the 1.97.1 MSRV. No public API changes since 0.2.0.

### Notes

- 0.2.1 was never tagged or published: its release PR was merged after main had moved on, so the
  release check refused it. This release includes the dependency refreshes that 0.2.1 carried.

## [0.2.0] - 2026-11-18

### Changed

- Replace chrono with maintained Jiff 1.0.1 for model modification, model expiry,
  health timestamps and timestamp examples. These public Rust fields now use
  `ollama_rust_sdk::Timestamp`; callers constructing them must migrate from
  `chrono::DateTime<Utc>`. This requires the next minor release, not a patch.
  API JSON retains ordinary RFC 3339 UTC instants, nanosecond precision and optional values.
  Jiff uses the Unix timescale and does not represent leap seconds: an input
  second of `60` is normalized to `59`, preserving its fractional digits. For
  example, `2016-12-31T23:59:60.123456789Z` becomes
  `2016-12-31T23:59:59.123456789Z`. This is an intentional parsing change from
  chrono and is covered at the public JSON model boundary.
  No exception is added for RUSTSEC-2026-0543.

### Fixed

- `release.yml` writes the Windows archive's `.sha256` file with an LF line ending, like the Unix
  archives' files. The `ollama-cli-windows-amd64.zip.sha256` assets of 0.1.5 and 0.1.6 end in CRLF,
  so `shasum -a 256 -c` and macOS `sha256sum -c` report the archive as missing; check one with
  `tr -d '\r' < ollama-cli-windows-amd64.zip.sha256 | shasum -a 256 -c` (the hash itself is correct).

## [0.1.6] - 2026-10-06

### Documentation

- Audited current official Ollama APIs and recorded a prioritized feature and correctness plan
- Reworked the README around verified SDK capabilities, a compile-checked quickstart, and explicit
  reliability and support guidance
- Added source-derived API coverage and configuration references
- Moved the supplemental raw curl examples under `docs/` and added a documentation index
- Added a documentation contract that checks metadata, feature flags, quickstart drift, unsupported
  claims, and local links in CI

### Changed

- Pinned development, fixed CI jobs, release builds and Docker to stable Rust 1.99.0 while retaining
  and testing the consumer MSRV of 1.97.1
- Upgraded twelve direct/development crates and refreshed the stable, non-yanked dependency graph,
  including rustls 0.23.45 for RUSTSEC-2026-0285
- Refreshed immutable GitHub Action pins and pinned development/CI command-line tools
- Added worktree-aware repository hook installation; aligned local feature, lint and MSRV checks
  with CI, and made security and dependency gate failures propagate
- Updated the Docker certificate pin to match Bookworm and prevent the existing downgrade failure
- Moved the container image off Debian 12: the builder is `rust:1.99.0-trixie` and the runtime
  is `gcr.io/distroless/cc-debian13:nonroot` (both digest-pinned), running as the distroless
  `nonroot` user (UID 65532) with `tini` as PID 1; CI now smoke-tests `--version`, `--help`,
  the non-root user and the embedded SBOM
- Publish to crates.io through trusted publishing (GitHub OIDC in the `crates-io` environment)
  instead of a stored API token; a failed publish fails the release, and a re-run skips a
  version that is already on crates.io
- Cut releases and open weekly dependency PRs as the `threatflux-automation` GitHub App, so the
  release tag starts `release.yml` and `docker.yml` once each and dependency PR CI runs without
  approval; the release automation is pinned to `ThreatFlux/github_actions` v0.7.7, and
  `docker.yml` no longer builds a `chore: release vX.Y.Z` commit on `main` as well as on its tag
- Replaced placeholder Cargo package metadata with the canonical ThreatFlux repository and
  documentation URLs
- Each GitHub Release now carries a CycloneDX 1.5 SBOM of the crate covering every target platform
  (`ollama-cli-vX.Y.Z.cdx.json`) and its SHA-256 checksum next to the CLI archives
- Refreshed `Cargo.lock`: h2 0.4.20, hyper 1.12.0, jiff 0.2.38 and want 0.3.2

### Fixed

- GitHub Release notes were only a `## Release vX.Y.Z` heading: `release.yml` looked for a root
  `CHANGELOG.md` that does not exist and its section extraction stopped at the heading line. The
  notes are now this file's version section followed by GitHub's generated pull request list,
  and they replace the heading-only body auto-release creates without overwriting edited notes

## [0.1.5] - 2026-08-01

### Added

- ARCHITECTURE.md with component map and design decisions
- CHANGELOG.md following Keep a Changelog format
- RELEASING.md with maintainer release runbook
- CONTRIBUTING.md, SECURITY.md, CODE_OF_CONDUCT.md governance files
- GitHub issue templates (bug report, feature request) and PR template
- CODEOWNERS file for review assignments
- `.editorconfig`, `.dockerignore`, `.cargo/config.toml` configuration
- Dependabot configuration for automated dependency updates
- `rust-toolchain.toml` pinning to Rust 1.97.1
- `clippy.toml` and `rustfmt.toml` for consistent code style
- Release profile with LTO, single codegen unit, panic=abort, strip
- Secret scanning (TruffleHog) in security workflow
- CycloneDX SBOM generation for supply chain transparency
- OSSF Scorecard integration

### Changed

- Upgraded to Rust 2024 edition with MSRV 1.97.1
- Updated all dependencies to latest stable versions
- Pinned all GitHub Actions to commit SHAs for supply-chain security
- Restructured CI with quick-check gate, cargo-hack feature powerset testing
- Added pedantic and nursery clippy lints to CI
- Improved release workflow with proper version validation and multi-platform builds
- Auto-release workflow now uses conventional commits for version determination

### Maintenance

- Refreshed Rust dependencies and Cargo.lock to the latest compatible stable releases
- Updated Docker and CI toolchains to Rust 1.97.1
- Updated pinned GitHub Actions and security tooling

## [0.1.1] - 2025-03-24

### Added

- Initial public release
- Complete Ollama API coverage (generate, chat, embed, models, blobs)
- Streaming support for chat and generation
- Builder pattern for request construction
- CLI tool for command-line usage
- Comprehensive test suite (130+ tests)
- Multi-platform CI (Linux, macOS, Windows)
- Code coverage with cargo-llvm-cov
- Security auditing with cargo-audit and cargo-deny

[Unreleased]: https://github.com/ThreatFlux/ollama_rust_sdk/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/ThreatFlux/ollama_rust_sdk/compare/v0.2.3...v0.3.0
[0.2.2]: https://github.com/ThreatFlux/ollama_rust_sdk/compare/v0.2.0...v0.2.2
[0.2.0]: https://github.com/ThreatFlux/ollama_rust_sdk/compare/v0.1.6...v0.2.0
[0.1.6]: https://github.com/ThreatFlux/ollama_rust_sdk/compare/v0.1.5...v0.1.6
[0.1.5]: https://github.com/ThreatFlux/ollama_rust_sdk/compare/v0.1.4...v0.1.5
[0.1.1]: https://github.com/ThreatFlux/ollama_rust_sdk/releases/tag/v0.1.1
