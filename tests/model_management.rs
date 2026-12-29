//! Model creation and publishing against payloads shaped as Ollama documents them.

use futures_util::StreamExt;
use ollama_rust_sdk::{CreateModelRequest, OllamaClient, OllamaError};
use serde_json::json;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_json, method, path},
};

const CREATE_STREAM: &str = concat!(
    r#"{"status":"reading model metadata"}"#,
    "\n",
    r#"{"status":"creating system layer"}"#,
    "\n",
    r#"{"status":"using already created layer sha256:22f7f8ef5f4c"}"#,
    "\n",
    r#"{"status":"writing manifest"}"#,
    "\n",
    r#"{"status":"success"}"#,
    "\n",
);

async fn server(
    endpoint: &str,
    request: serde_json::Value,
    response: ResponseTemplate,
) -> (MockServer, OllamaClient) {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(endpoint))
        .and(body_json(request))
        .respond_with(response)
        .expect(1)
        .mount(&server)
        .await;
    let client = OllamaClient::new(server.uri()).unwrap();
    (server, client)
}

#[tokio::test]
async fn create_sends_the_source_model_and_settings() {
    let (_server, client) = server(
        "/api/create",
        json!({
            "model": "mario",
            "from": "gemma4",
            "system": "You are Mario from Super Mario Bros.",
            "stream": false
        }),
        ResponseTemplate::new(200).set_body_json(json!({"status": "success"})),
    )
    .await;

    let request = CreateModelRequest::new("mario")
        .from_model("gemma4")
        .system("You are Mario from Super Mario Bros.");
    assert!(client.create(request).await.unwrap().is_success());
}

#[tokio::test]
async fn create_streams_typed_progress_from_uploaded_files() {
    let digest = "sha256:432f310a77f4650a88d0fd59ecdd7cebed8d684bafea53cbff0473542964f0c3";
    let (_server, client) = server(
        "/api/create",
        json!({
            "model": "my-gguf-model",
            "files": {"test.gguf": digest},
            "quantize": "q4_K_M",
            "stream": true
        }),
        ResponseTemplate::new(200).set_body_string(CREATE_STREAM),
    )
    .await;

    let request =
        CreateModelRequest::new("my-gguf-model").file("test.gguf", digest).quantize("q4_K_M");
    let updates: Vec<_> =
        client.create_stream(request).await.unwrap().map(Result::unwrap).collect().await;
    assert_eq!(updates.len(), 5);
    assert_eq!(updates[1].status, "creating system layer");
    assert!(updates[4].is_success());
}

#[tokio::test]
async fn create_reports_refusals_before_and_during_the_stream() {
    let request = json!({"model": "empty", "stream": true});
    let (_server, client) = server(
        "/api/create",
        request.clone(),
        ResponseTemplate::new(400)
            .set_body_json(json!({"error": "neither 'from' or 'files' was specified"})),
    )
    .await;
    match client.create_stream(CreateModelRequest::new("empty")).await {
        Err(OllamaError::ServerError { status: 400, message }) => {
            assert!(message.contains("neither 'from' or 'files' was specified"));
        }
        other => panic!("expected a server error, got {:?}", other.map(|_| ())),
    }

    let (_server, client) = server(
        "/api/create",
        request,
        ResponseTemplate::new(200)
            .set_body_string("{\"status\":\"parsing GGUF\"}\n{\"error\":\"invalid file magic\"}\n"),
    )
    .await;
    let progress = client.create_stream(CreateModelRequest::new("empty")).await.unwrap();
    assert!(matches!(
        progress.wait().await,
        Err(OllamaError::StreamError(message)) if message == "invalid file magic"
    ));
}
