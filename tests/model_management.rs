//! Model creation and publishing against payloads shaped as Ollama documents them.

use futures_util::StreamExt;
use ollama_rust_sdk::{
    CreateModelRequest, OllamaClient, OllamaError, models::model_info::PushRequest,
};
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

#[tokio::test]
async fn waiting_for_a_creation_outlasts_the_pull_of_its_source() {
    // The server pulls a missing source model first and reports that pull's success too.
    let pulled = "{\"status\":\"pulling manifest\"}\n{\"status\":\"success\"}\n";
    for (rest, succeeds) in [
        (CREATE_STREAM, true),
        ("{\"error\":\"disk full\"}\n", false),
        ("{\"status\":\"creating system layer\"}\n", false),
    ] {
        let (_server, client) = server(
            "/api/create",
            json!({"model": "mario", "from": "gemma4", "stream": true}),
            ResponseTemplate::new(200).set_body_string(format!("{pulled}{rest}")),
        )
        .await;
        let request = CreateModelRequest::new("mario").from_model("gemma4");
        let outcome = client.create_stream(request).await.unwrap().wait().await;
        assert_eq!(outcome.is_ok(), succeeds, "{rest}: {outcome:?}");
    }
}

#[tokio::test]
async fn push_reports_success_with_and_without_progress() {
    let (_server, client) = server(
        "/api/push",
        json!({"model": "example/mario:1b", "stream": false}),
        ResponseTemplate::new(200).set_body_json(json!({"status": "success"})),
    )
    .await;
    assert!(client.push_model("example/mario:1b").await.unwrap().is_success());

    let (_server, client) = server(
        "/api/push",
        json!({"model": "example/mario:1b", "insecure": true, "stream": true}),
        ResponseTemplate::new(200).set_body_string(concat!(
            r#"{"status":"retrieving manifest"}"#,
            "\n",
            r#"{"status":"pushing 970aa74c0a90","digest":"sha256:970aa74c0a90","total":274290656}"#,
            "\n",
            r#"{"status":"pushing 970aa74c0a90","digest":"sha256:970aa74c0a90","total":274290656,"completed":137145328}"#,
            "\n",
            r#"{"status":"success"}"#,
            "\n",
        )),
    )
    .await;
    let request = PushRequest::new("example/mario:1b").insecure(true);
    let updates: Vec<_> =
        client.push_model_stream(request).await.unwrap().map(Result::unwrap).collect().await;
    assert_eq!(updates.len(), 4);
    assert_eq!(updates[1].percentage(), Some(0.0));
    assert_eq!(updates[2].percentage(), Some(50.0));
    assert_eq!(updates[2].digest.as_deref(), Some("sha256:970aa74c0a90"));
    assert!(updates[3].is_success());
}

#[tokio::test]
async fn operations_without_progress_must_report_success() {
    for (body, is_error_object) in [
        (r#"{"error":"failed"}"#, true),
        ("{}", false),
        (r#"{"status":"writing manifest"}"#, false),
        ("not json", false),
    ] {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_string(body))
            .expect(3)
            .mount(&server)
            .await;
        let client = OllamaClient::new(server.uri()).unwrap();
        let results = [
            client.create(CreateModelRequest::new("mario").from_model("gemma4")).await.map(|_| ()),
            client.push_model("example/mario").await.map(|_| ()),
            client.pull_model("gemma4").await,
        ];
        for result in results {
            match result {
                Err(OllamaError::ServerError { status: 200, message }) if is_error_object => {
                    assert_eq!(message, "failed");
                }
                Err(OllamaError::InvalidResponse(_)) if !is_error_object => {}
                other => panic!("{body} must be refused, got {other:?}"),
            }
        }
    }
}

#[tokio::test]
async fn push_reports_a_refused_namespace() {
    let (_server, client) = server(
        "/api/push",
        json!({"model": "mario", "stream": true}),
        ResponseTemplate::new(200).set_body_string(
            "{\"status\":\"retrieving manifest\"}\n{\"error\":\"you are not authorized to push to this namespace\"}\n",
        ),
    )
    .await;
    let error = client.push_model_stream("mario").await.unwrap().wait().await.unwrap_err();
    assert!(error.to_string().contains("not authorized to push"));
}
