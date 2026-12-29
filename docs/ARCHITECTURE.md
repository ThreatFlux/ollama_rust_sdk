# Architecture

## Overview

The Ollama Rust SDK is a type-safe, async-first client library for the Ollama API. It provides builder-pattern request construction, streaming response handling, model-management operations, and clients for the OpenAI and Anthropic compatible routes through a layered architecture.

## Component Map

```mermaid
flowchart TB
    subgraph Public["Public API (lib.rs)"]
        CL[OllamaClient]
        GB[GenerateBuilder]
        CB[ChatBuilder]
        EB[EmbedRequestBuilder]
    end

    subgraph API["API Layer (api/)"]
        GA[GenerateApi]
        CA[ChatApi]
        EA[EmbeddingsApi]
        MA[ModelsApi]
        BA[BlobsApi]
        WA[WebApi]
        SO[SystemOneApi]
        OA[OpenAiApi]
        AA[AnthropicApi]
    end

    subgraph Models["Models (models/)"]
        GR[GenerateRequest/Response]
        CR[ChatRequest/Response]
        ER[EmbedRequest/Response]
        MI[ModelInfo/ModelList]
        OPT[Options]
    end

    subgraph Infra["Infrastructure"]
        HC[HttpClient]
        CFG[ClientConfig]
        ERR[OllamaError]
        ND[NdjsonStream]
        SSE[EventStream]
        STR[ChatStream / GenerateStream / ProgressStream]
    end

    CL --> GB & CB & EB
    GB --> GA
    CB --> CA
    EB --> EA
    CL --> MA & BA & WA & SO & OA & AA
    GA & CA & EA & MA & BA & WA & SO & OA & AA --> HC
    HC --> CFG
    GA & CA & MA --> STR
    STR --> ND
    OA & AA --> SSE
    GA --> GR
    CA --> CR
    EA --> ER
    MA --> MI
```

## Key Design Decisions

**Why builder pattern for requests?** Ollama API requests have many optional parameters. Builders provide a fluent, type-safe interface that makes common cases simple and complex cases possible without constructor explosion.

**Why `Arc<HttpClient>` shared across builders?** Builders need to own a reference to the HTTP client to send requests, but the client should be shared across concurrent requests. `Arc` enables this without lifetime complications.

**Why `impl Stream` with `use<>` for streaming?** Rust 2024 edition changed lifetime capture rules for `impl Trait`. The `use<>` syntax explicitly declares that the returned stream does not capture the input reference lifetime, enabling the caller to own the stream independently.

**Why one line decoder under both stream formats?** A network chunk can end anywhere, even inside a character. `streaming/lines.rs` buffers bytes until a line is complete, with an 8 MiB limit, and both the NDJSON decoder of the native routes and the server-sent event decoder of the compatible routes read from it. Each ends its stream after the final record or the first error, and reports a missing final record as an error.

**Why `openai()` and `anthropic()` handles?** The compatible routes repeat what the native ones do, in another shape. Their own handles and model modules keep those shapes from mixing with the native types.

**Why separate API and builder layers?** The API layer contains raw HTTP interaction logic. The builder layer provides ergonomic construction. This separation keeps HTTP concerns isolated and makes the builder API testable without network calls.

**Why `cargo-deny` alongside `cargo audit`?** `cargo audit` checks the RustSec advisory database. `cargo-deny` adds license policy, duplicate dependency detection, and source restrictions. Together they cover both security and compliance.
