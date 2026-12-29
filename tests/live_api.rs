//! Checks against a running Ollama server.
//!
//! These run only when `TEST_MODEL` names an installed completion model, as it does in the
//! "Ollama Integration Tests" workflow. `OLLAMA_BASE_URL` selects the server. They load, create and
//! delete models, so run them on one thread: `cargo test --test live_api -- --test-threads=1`.

use futures_util::{FutureExt, StreamExt};
use ollama_rust_sdk::{
    ClientConfig, CreateModelRequest, OllamaClient, OllamaError,
    models::{
        anthropic::{InputMessage, MessagesRequest},
        common::{KeepAlive, ResponseFormat},
        openai::{ChatCompletionMessage, ChatCompletionRequest, CompletionRequest},
        responses::ResponsesRequest,
    },
};
use serde_json::{Value, json};
use std::{panic::AssertUnwindSafe, time::Duration};

/// The client and model to test with, or `None` when no live server was configured.
fn live() -> Option<(OllamaClient, String)> {
    let Ok(model) = std::env::var("TEST_MODEL") else {
        println!("TEST_MODEL is not set, skipping live test");
        return None;
    };
    let base_url =
        std::env::var("OLLAMA_BASE_URL").unwrap_or_else(|_| "http://127.0.0.1:11434".to_string());
    let config =
        ClientConfig::builder().base_url(base_url).timeout(Duration::from_mins(5)).build().unwrap();
    Some((OllamaClient::with_config(config).unwrap(), model))
}

#[tokio::test]
async fn uploads_a_blob_and_finds_it() {
    let Some((client, _)) = live() else { return };
    let data = b"ollama rust sdk live blob".to_vec();
    let digest = "sha256:fbbd6c6573f5d1e2883e222c9d19478671397880a304db7b875b2a8b0fc44f59";

    client.create_blob(digest, data.clone()).await.unwrap();
    assert!(client.blob_exists(digest).await.unwrap());

    // The server computes the digest itself, so this proves that the bytes arrived unchanged.
    let other = "sha256:29fdb92e57cf0827ded04ae6461b5931d01fa595843f55d36f5b275a52087dd2";
    assert!(!client.blob_exists(other).await.unwrap());
    assert!(matches!(
        client.create_blob(other, data).await,
        Err(OllamaError::ServerError { status: 400, .. })
    ));
}

#[tokio::test]
async fn creates_a_model_from_another_and_deletes_it() {
    let Some((client, model)) = live() else { return };
    // The name is new in each run, so this never touches a model that someone else created.
    let created = format!("ollama-rust-sdk-live-test-{}", uuid::Uuid::new_v4().simple());

    // Delete the model even when a check on it fails, and then report that failure.
    let checks = AssertUnwindSafe(check_created_model(&client, &model, &created));
    let outcome = checks.catch_unwind().await;
    let deleted = client.delete_model(&created).await;
    if let Err(failure) = outcome {
        std::panic::resume_unwind(failure);
    }
    deleted.unwrap();

    let refused = client.create(CreateModelRequest::new(&created)).await;
    assert!(matches!(refused, Err(OllamaError::ServerError { status: 400, .. })), "{refused:?}");
}

async fn check_created_model(client: &OllamaClient, model: &str, created: &str) {
    let request = |system: &str| {
        CreateModelRequest::new(created)
            .from_model(model)
            .system(system)
            .parameter("temperature", 0.1)
    };

    let update = client.create(request("Answer in French.")).await.unwrap();
    assert!(update.is_success(), "{update:?}");
    client.create_stream(request("Answer in Dutch.")).await.unwrap().wait().await.unwrap();

    let info = client.show_model(created).await.unwrap();
    assert_eq!(info.system.as_deref(), Some("Answer in Dutch."));
    assert!(info.parameters.unwrap().contains("temperature"));
}

/// Context length of the model if it is loaded, whatever else the server runs.
async fn running_context(client: &OllamaClient, model: &str) -> Option<u64> {
    let running = client.list_running_models().await.unwrap().models;
    // The server lists a model that was named without a tag as `latest`.
    let latest = format!("{model}:latest");
    let loaded = running.into_iter().find(|it| it.name == model || it.name == latest)?;
    Some(loaded.context_length.expect("a loaded model has a context length"))
}

#[tokio::test]
async fn streams_complete_with_every_record() {
    let Some((client, model)) = live() else { return };
    let stream = client
        .generate()
        .model(&model)
        .prompt("Count from 1 to 20, separated by commas.")
        .temperature(0.0)
        .max_tokens(60)
        .stream()
        .await
        .unwrap();
    let chunks: Vec<_> = stream.map(Result::unwrap).collect().await;
    let last = chunks.last().unwrap();
    assert!(last.done);
    assert!(chunks.iter().rev().skip(1).all(|chunk| !chunk.done));
    // Each token arrives in its own record, apart from ones held back as partial characters.
    assert!(chunks.len() > 10, "{} chunks", chunks.len());

    let response = client
        .chat()
        .model(&model)
        .add_user_message("Say hello.")
        .max_tokens(20)
        .stream()
        .await
        .unwrap()
        .collect_response()
        .await
        .unwrap();
    assert_ne!(response.message.content, "");
}

#[tokio::test]
async fn keep_alive_decides_whether_the_model_stays_loaded() {
    let Some((client, model)) = live() else { return };
    let generate = |keep_alive| {
        client.generate().model(&model).prompt("Hi").max_tokens(1).keep_alive(keep_alive).send()
    };

    generate(KeepAlive::Forever).await.unwrap();
    assert!(running_context(&client, &model).await.is_some());

    generate(KeepAlive::Never).await.unwrap();
    for _ in 0..40 {
        if running_context(&client, &model).await.is_none() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    panic!("the model is still loaded 20 seconds after KeepAlive::Never");
}

#[tokio::test]
async fn a_schema_shapes_the_reply_and_logprobs_describe_it() {
    let Some((client, model)) = live() else { return };
    let schema = json!({
        "type": "object",
        "properties": {"city": {"type": "string"}, "population": {"type": "integer"}},
        "required": ["city", "population"]
    });
    let response = client
        .chat()
        .model(&model)
        .add_user_message("Name a city and its population as JSON.")
        .format(ResponseFormat::Schema(schema))
        .logprobs(true)
        .top_logprobs(2)
        .temperature(0.0)
        .max_tokens(100)
        .send()
        .await
        .unwrap();
    let reply: Value = serde_json::from_str(&response.message.content).unwrap();
    assert!(reply["city"].is_string() && reply["population"].is_i64(), "{reply}");
    let logprobs = response.logprobs.unwrap();
    assert!(logprobs.iter().all(|token| token.top_logprobs.len() == 2), "{logprobs:?}");
}

#[tokio::test]
async fn model_details_name_capabilities_and_context_length() {
    let Some((client, model)) = live() else { return };
    let info = client.show_model(&model).await.unwrap();
    assert!(info.has_capability("completion"), "{:?}", info.capabilities);
    assert!(info.context_length().unwrap() > 0);

    client.generate().model(&model).prompt("Hi").max_tokens(1).send().await.unwrap();
    assert!(running_context(&client, &model).await.unwrap() > 0);
}

#[tokio::test]
async fn openai_routes_answer_whole_and_streamed() {
    let Some((client, model)) = live() else { return };
    let openai = client.openai();
    assert!(openai.models().await.unwrap().data.iter().any(|listed| listed.id == model));
    assert_eq!(openai.model(&model).await.unwrap().id, model);

    let request = ChatCompletionRequest::new(&model)
        .message(ChatCompletionMessage::user("Say hello."))
        .max_completion_tokens(20);
    let completion = openai.chat_completion(request.clone()).await.unwrap();
    assert_ne!(completion.message().unwrap().text(), None);
    assert!(completion.usage.unwrap().completion_tokens > 0);

    let stream = openai.chat_completion_stream(request.include_usage()).await.unwrap();
    let chunks: Vec<_> = stream.map(Result::unwrap).collect().await;
    assert_ne!(chunks.iter().filter_map(|chunk| chunk.text()).collect::<String>(), "");
    assert!(chunks.last().unwrap().usage.as_ref().unwrap().completion_tokens > 0);

    let request = CompletionRequest::new(&model, "One, two, three,").max_tokens(8);
    assert_ne!(openai.completion(request.clone()).await.unwrap().text(), None);
    let pieces: Vec<_> =
        openai.completion_stream(request).await.unwrap().map(Result::unwrap).collect().await;
    assert_ne!(pieces.iter().filter_map(|piece| piece.text()).collect::<String>(), "");

    let request = ChatCompletionRequest::new("no-such-model")
        .message(ChatCompletionMessage::user("Say hello."));
    let refused = openai.chat_completion_stream(request).await.map(|_| ());
    assert!(matches!(refused, Err(OllamaError::ServerError { status: 404, .. })), "{refused:?}");
}

#[tokio::test]
async fn responses_answer_whole_and_streamed() {
    let Some((client, model)) = live() else { return };
    let request =
        ResponsesRequest::new(&model, "Say hello.").instructions("Be brief.").max_output_tokens(40);
    let response = client.openai().response(request.clone()).await.unwrap();
    assert_ne!(response.output_text(), "");

    let stream = client.openai().response_stream(request).await.unwrap();
    let events: Vec<_> = stream.map(Result::unwrap).collect().await;
    let text: String = events.iter().filter_map(|event| event.output_text_delta()).collect();
    assert_eq!(events.last().unwrap().response.as_ref().unwrap().output_text(), text);
}

#[tokio::test]
async fn anthropic_route_answers_whole_and_streamed() {
    let Some((client, model)) = live() else { return };
    let request =
        MessagesRequest::new(&model, 20).system("Be brief.").message(InputMessage::user("Hello!"));
    let reply = client.anthropic().message(request.clone()).await.unwrap();
    assert_ne!(reply.text(), "");
    assert!(reply.usage.output_tokens > 0);

    let stream = client.anthropic().message_stream(request).await.unwrap();
    let events: Vec<_> = stream.map(Result::unwrap).collect().await;
    assert_ne!(events.iter().filter_map(|event| event.text()).collect::<String>(), "");
}
