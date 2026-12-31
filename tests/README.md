# Tests

Unit tests sit beside the code in `#[cfg(test)]` modules under `src/`. This directory holds the tests
that use only the public API.

| File | What it checks | Needs a server |
| --- | --- | --- |
| `stream_framing.rs`, `model_management.rs`, `generation_fields.rs`, `web_tools.rs`, `system_one.rs`, `openai_compat.rs`, `audio.rs`, `anthropic_compat.rs`, `timestamp_wire_contract.rs` | Requests and replies against payloads shaped as Ollama documents them, on a mock server | No |
| `live_api.rs` | Blob upload, model creation and deletion, streams, keep-alive, schemas, log probabilities, model details and the compatible routes | Yes, and `TEST_MODEL` set to an installed completion model |
| `integration.rs` | Health, model listing, generation, performance metrics and embeddings | Skips without one |
| `performance.rs` | Prints timings for generation, streaming, chat and embeddings; asserts no limits | Skips without one |

`integration.rs` and `performance.rs` use `http://localhost:11434` and whatever models it has.
`live_api.rs` uses `OLLAMA_BASE_URL`, or `http://127.0.0.1:11434` when it is not set. It fails when
the server disagrees with the SDK, and deletes the model that it creates. The "Ollama Integration
Tests" workflow runs `integration.rs` and `live_api.rs` against a real server.

## Running

```bash
# The whole suite without the live checks
env -u TEST_MODEL cargo test --locked --all-features

# One module or one file
cargo test --lib error::tests
cargo test --test openai_compat

# The live checks need an installed completion model; an embedding-only model can't run them.
# One at a time, because they load and unload models.
TEST_MODEL="your-completion-model" cargo test --test live_api -- --test-threads=1

# Timings, with their output
cargo test --test performance -- --nocapture
```

`env -u TEST_MODEL` keeps `live_api.rs` out of the first command when your shell sets that variable.
The live checks fail if they can't reach their server or the model can't generate text;
`ollama show your-completion-model` lists `completion` among the capabilities of one that can, and
reads its server from `OLLAMA_HOST`. `integration.rs` and `performance.rs` skip
without a server; when one answers on `http://localhost:11434`, they load and run its models.

`make coverage-summary` prints line coverage, and `make coverage-html` writes a report to
`target/llvm-cov/html/`. Both use `cargo-llvm-cov`, which `make dev-setup` installs.

## Adding tests

- Test a new or changed route against a mock server: the request path and body, a documented reply, and
  an error status.
- For a stream, also cover records that a network chunk splits, an error record, and a missing final
  record.
- Add a live check only for behavior that a small text model can show.
