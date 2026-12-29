//! Checks against a running Ollama server.
//!
//! These run only when `TEST_MODEL` names an installed completion model, as it does in the
//! "Ollama Integration Tests" workflow. `OLLAMA_BASE_URL` selects the server. They load, create and
//! delete models, so run them on one thread: `cargo test --test live_api -- --test-threads=1`.

use futures_util::StreamExt;
use ollama_rust_sdk::{
    ClientConfig, CreateModelRequest, OllamaClient, OllamaError, models::common::KeepAlive,
};
use std::time::Duration;

const CREATED_MODEL: &str = "ollama-rust-sdk-live-test";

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
    let request = |system: &str| {
        CreateModelRequest::new(CREATED_MODEL)
            .from_model(&model)
            .system(system)
            .parameter("temperature", 0.1)
    };

    let update = client.create(request("Answer in French.")).await.unwrap();
    assert!(update.is_success(), "{update:?}");
    client.create_stream(request("Answer in Dutch.")).await.unwrap().wait().await.unwrap();

    let info = client.show_model(CREATED_MODEL).await.unwrap();
    assert_eq!(info.system.as_deref(), Some("Answer in Dutch."));
    assert!(info.parameters.unwrap().contains("temperature"));
    client.delete_model(CREATED_MODEL).await.unwrap();

    let refused = client.create(CreateModelRequest::new(CREATED_MODEL)).await;
    assert!(matches!(refused, Err(OllamaError::ServerError { status: 400, .. })), "{refused:?}");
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
    assert!(!client.list_running_models().await.unwrap().models.is_empty());

    generate(KeepAlive::Never).await.unwrap();
    for _ in 0..40 {
        if client.list_running_models().await.unwrap().models.is_empty() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    panic!("the model is still loaded 20 seconds after KeepAlive::Never");
}
