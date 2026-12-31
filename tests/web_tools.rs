//! Hosted web search and fetch against payloads shaped as Ollama documents them.

use ollama_rust_sdk::{ClientConfig, OllamaClient, OllamaError, WebSearchRequest};
use serde_json::{Value, json};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_json, header, method, path},
};

async fn server(
    endpoint: &str,
    request: Value,
    response: ResponseTemplate,
) -> (MockServer, OllamaClient) {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(endpoint))
        .and(header("authorization", "Bearer test-key"))
        .and(body_json(request))
        .respond_with(response)
        .expect(1)
        .mount(&server)
        .await;
    let config = ClientConfig::builder().base_url(server.uri()).api_key("test-key\n").build();
    (server, OllamaClient::with_config(config.unwrap()).unwrap())
}

#[tokio::test]
async fn search_accepts_a_query_or_a_request() {
    let body = json!({"results": [{
        "title": "Ollama",
        "url": "https://ollama.com/",
        "content": "Cloud models are now available..."
    }]});
    let response = || ResponseTemplate::new(200).set_body_json(&body);

    let (_server, client) =
        server("/api/web_search", json!({"query": "what is ollama?"}), response()).await;
    let results = client.web_search("what is ollama?").await.unwrap().results;
    assert_eq!(results[0].url, "https://ollama.com/");

    let (_server, client) =
        server("/api/web_search", json!({"query": "ollama", "max_results": 1}), response()).await;
    let request = WebSearchRequest::new("ollama").max_results(1);
    assert_eq!(client.web_search(request).await.unwrap().results.len(), 1);
}

#[tokio::test]
async fn fetch_reads_a_page_with_and_without_links() {
    for (links, expected) in [(json!(["http://ollama.com/models"]), 1), (json!([]), 0)] {
        let (_server, client) = server(
            "/api/web_fetch",
            json!({"url": "ollama.com"}),
            ResponseTemplate::new(200).set_body_json(json!({
                "title": "Ollama",
                "content": "[Cloud models](https://ollama.com/blog/cloud-models) are now available",
                "links": links
            })),
        )
        .await;
        let page = client.web_fetch("ollama.com").await.unwrap();
        assert_eq!(page.title, "Ollama");
        assert_eq!(page.links.len(), expected);
    }
}

#[tokio::test]
async fn a_refused_key_is_reported_without_the_key() {
    let (_server, client) = server(
        "/api/web_search",
        json!({"query": "ollama"}),
        ResponseTemplate::new(401).set_body_json(json!({"error": "unauthorized"})),
    )
    .await;
    let error = client.web_search("ollama").await.unwrap_err();
    assert!(matches!(&error, OllamaError::ServerError { status: 401, .. }));
    assert!(!format!("{error} {error:?} {client:?}").contains("test-key"));
}
