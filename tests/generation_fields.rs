//! Generation settings and metadata against payloads shaped as Ollama documents them.

use ollama_rust_sdk::{KeepAlive, OllamaClient, ResponseFormat};
use serde_json::{Value, json};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_json, method, path},
};

async fn server(endpoint: &str, request: Value, body: String) -> (MockServer, OllamaClient) {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(endpoint))
        .and(body_json(request))
        .respond_with(ResponseTemplate::new(200).set_body_string(body))
        .expect(1)
        .mount(&server)
        .await;
    let client = OllamaClient::new(server.uri()).unwrap();
    (server, client)
}

#[tokio::test]
async fn generate_sends_the_current_controls_and_reads_the_metadata() {
    let (_server, client) = server(
        "/api/generate",
        json!({
            "model": "codellama:code",
            "prompt": "def compute_gcd(a, b):",
            "suffix": "    return result",
            "stream": false,
            "format": {"type": "object"},
            "keep_alive": 0,
            "think": false,
            "truncate": false,
            "shift": false,
            "logprobs": true,
            "top_logprobs": 2,
            "options": {"min_p": 0.05}
        }),
        json!({
            "model": "codellama:code",
            "created_at": "2025-10-17T23:14:07.414671Z",
            "response": "Hello",
            "thinking": "A greeting.",
            "done": true,
            "done_reason": "length",
            "total_duration": 174_560_334,
            "load_duration": 101_397_084,
            "prompt_eval_count": 11,
            "prompt_eval_cached_count": 8,
            "prompt_eval_duration": 1_000_000_000,
            "eval_count": 18,
            "eval_duration": 52_479_709,
            "logprobs": [{
                "token": "Hello",
                "logprob": -0.25,
                "bytes": [72, 101, 108, 108, 111],
                "top_logprobs": [
                    {"token": "Hello", "logprob": -0.25, "bytes": [72, 101, 108, 108, 111]},
                    {"token": "Hi", "logprob": -1.5}
                ]
            }]
        })
        .to_string(),
    )
    .await;

    let response = client
        .generate()
        .model("codellama:code")
        .prompt("def compute_gcd(a, b):")
        .suffix("    return result")
        .format(ResponseFormat::Schema(json!({"type": "object"})))
        .keep_alive(KeepAlive::Never)
        .think(false)
        .truncate(false)
        .shift(false)
        .top_logprobs(2)
        .options(ollama_rust_sdk::Options::new().min_p(0.05))
        .send()
        .await
        .unwrap();

    assert_eq!(response.created_at.unwrap().to_string(), "2025-10-17T23:14:07.414671Z");
    assert_eq!(response.done_reason.as_deref(), Some("length"));
    assert_eq!(response.thinking.as_deref(), Some("A greeting."));
    assert_eq!(response.prompt_eval_cached_count, Some(8));
    assert_eq!(response.prompt_eval_rate(), Some(3.0));
    let logprobs = response.logprobs.unwrap();
    assert_eq!(logprobs[0].bytes.as_deref(), Some(b"Hello".as_slice()));
    assert_eq!(logprobs[0].top_logprobs[1].token, "Hi");
    assert_eq!(logprobs[0].top_logprobs[1].bytes, None);
}

#[tokio::test]
async fn a_collected_chat_joins_log_probabilities_and_keeps_the_final_metadata() {
    let record = |token: &str, done: bool| {
        let mut record = json!({
            "model": "gemma4",
            "created_at": "2025-10-17T23:14:07.414671Z",
            "message": {"role": "assistant", "content": token},
            "done": done,
            "logprobs": [{"token": token, "logprob": -0.5}]
        });
        if done {
            record["done_reason"] = json!("stop");
            record["prompt_eval_cached_count"] = json!(0);
        }
        record.to_string()
    };
    let (_server, client) = server(
        "/api/chat",
        json!({
            "model": "gemma4",
            "messages": [{"role": "user", "content": "Hi"}],
            "stream": true,
            "logprobs": true
        }),
        format!("{}\n{}\n", record("Hel", false), record("lo", true)),
    )
    .await;

    let stream =
        client.chat().model("gemma4").add_user_message("Hi").logprobs(true).stream().await.unwrap();
    let response = stream.collect_response().await.unwrap();
    assert_eq!(response.content(), "Hello");
    assert_eq!(response.done_reason.as_deref(), Some("stop"));
    assert_eq!(response.prompt_eval_cached_count, Some(0));
    let tokens: Vec<_> =
        response.logprobs.unwrap().into_iter().map(|logprob| logprob.token).collect();
    assert_eq!(tokens, ["Hel", "lo"]);
}

#[tokio::test]
async fn embeddings_accept_a_number_of_dimensions() {
    let (_server, client) = server(
        "/api/embed",
        json!({"model": "embeddinggemma", "input": ["one", "two"], "dimensions": 2}),
        json!({
            "model": "embeddinggemma",
            "embeddings": [[0.01, -0.02], [0.03, 0.04]],
            "total_duration": 14_143_917,
            "load_duration": 1_019_500,
            "prompt_eval_count": 8
        })
        .to_string(),
    )
    .await;

    let request =
        client.embed().model("embeddinggemma").input(vec!["one", "two"]).dimensions(2).send();
    assert_eq!(request.await.unwrap().dimensions(), Some(2));
}
