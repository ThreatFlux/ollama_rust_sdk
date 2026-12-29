//! Main client for interacting with the Ollama API

use crate::{
    api::{
        anthropic::AnthropicApi, blobs::BlobsApi, embeddings::EmbeddingsApi, models::ModelsApi,
        openai::OpenAiApi, system_one::SystemOneApi, web::WebApi,
    },
    builders::{chat_builder::ChatBuilder, generate_builder::GenerateBuilder},
    config::{ClientConfig, OLLAMA_CLOUD_URL},
    error::{OllamaError, Result},
    models::{
        create::CreateModelRequest,
        embedding::EmbedRequest,
        model_info::{ModelInfo, ModelList, PushRequest, RunningModels, ShowRequest},
        system_one::{SystemOneRequest, SystemOneResponse},
        web::{WebFetchResponse, WebSearchRequest, WebSearchResponse},
    },
    streaming::progress::{ProgressStream, ProgressUpdate},
    utils::http::{HttpClient, read_json},
};
use serde_json::Value;
use std::{env, sync::Arc, time::Duration};

/// Main client for interacting with the Ollama API
#[derive(Debug, Clone)]
pub struct OllamaClient {
    /// HTTP client for making requests
    http_client: Arc<HttpClient>,
    /// Client configuration
    config: Arc<ClientConfig>,
}

impl OllamaClient {
    /// Create a new Ollama client with the default configuration
    pub fn new<U: AsRef<str>>(base_url: U) -> Result<Self> {
        let config = ClientConfig::new(base_url)?;
        Self::with_config(config)
    }

    /// Create a new Ollama client with custom configuration
    pub fn with_config(config: ClientConfig) -> Result<Self> {
        let http_client = HttpClient::new(config.clone())?;

        Ok(Self { http_client: Arc::new(http_client), config: Arc::new(config) })
    }

    /// Create a new Ollama client using environment variables.
    ///
    /// Supported variables:
    /// - `OLLAMA_BASE_URL` (defaults to `http://127.0.0.1:11434`)
    /// - `OLLAMA_TIMEOUT_SECS`
    /// - `OLLAMA_USER_AGENT`
    /// - `OLLAMA_API_HEADERS` (JSON object of header key/value pairs)
    pub fn from_env() -> Result<Self> {
        let base_url =
            env::var("OLLAMA_BASE_URL").unwrap_or_else(|_| "http://127.0.0.1:11434".to_string());
        let mut builder = ClientConfig::builder().base_url(base_url);

        if let Ok(timeout_raw) = env::var("OLLAMA_TIMEOUT_SECS") {
            let timeout_secs = timeout_raw.parse::<u64>().map_err(|err| {
                OllamaError::ConfigError(format!(
                    "Invalid OLLAMA_TIMEOUT_SECS value '{timeout_raw}': {err}"
                ))
            })?;
            builder = builder.timeout(Duration::from_secs(timeout_secs));
        }

        if let Ok(user_agent) = env::var("OLLAMA_USER_AGENT")
            && !user_agent.trim().is_empty()
        {
            builder = builder.user_agent(user_agent);
        }

        if let Ok(headers_raw) = env::var("OLLAMA_API_HEADERS") {
            for (key, value) in parse_env_headers(&headers_raw)? {
                builder = builder.header(key, value);
            }
        }

        let config = builder.build()?;
        Self::with_config(config)
    }

    /// Create a client for Ollama's hosted API at `https://ollama.com`
    ///
    /// Hosted models, web search and web fetch need an API key, and no local server.
    ///
    /// ```
    /// use ollama_rust_sdk::OllamaClient;
    ///
    /// let client = OllamaClient::cloud("your-api-key")?;
    /// assert_eq!(client.config().base_url.as_str(), "https://ollama.com/");
    /// # Ok::<(), ollama_rust_sdk::OllamaError>(())
    /// ```
    pub fn cloud<K: AsRef<str>>(api_key: K) -> Result<Self> {
        if api_key.as_ref().trim().is_empty() {
            return Err(OllamaError::ConfigError("The Ollama API key is empty".to_string()));
        }
        let config = ClientConfig::builder().base_url(OLLAMA_CLOUD_URL).api_key(api_key).build()?;
        Self::with_config(config)
    }

    /// Create a client for Ollama's hosted API with the key in `OLLAMA_API_KEY`
    ///
    /// [`from_env`](Self::from_env) doesn't read this variable, so the key can't reach a server
    /// that `OLLAMA_BASE_URL` names.
    pub fn cloud_from_env() -> Result<Self> {
        let api_key = env::var("OLLAMA_API_KEY")
            .map_err(|_| OllamaError::ConfigError("OLLAMA_API_KEY is not set".to_string()))?;
        Self::cloud(api_key)
    }

    /// Get the client configuration
    pub fn config(&self) -> &ClientConfig {
        &self.config
    }

    /// Check if the Ollama server is healthy
    pub async fn health(&self) -> Result<bool> {
        match self.http_client.get("").await {
            Ok(response) => Ok(response.status().is_success()),
            Err(_) => Ok(false),
        }
    }

    /// Get the Ollama server version
    pub async fn version(&self) -> Result<serde_json::Value> {
        read_json(self.http_client.get("api/version").await?).await
    }

    // Generation API methods

    /// Create a generate request builder
    pub fn generate(&self) -> GenerateBuilder {
        GenerateBuilder::new(self.http_client.clone())
    }

    // Chat API methods

    /// Create a chat request builder
    pub fn chat(&self) -> ChatBuilder {
        ChatBuilder::new(self.http_client.clone())
    }

    // Embeddings API methods

    /// Create an embeddings request builder
    pub fn embed(&self) -> EmbedRequestBuilder {
        EmbedRequestBuilder::new(self.http_client.clone())
    }

    // Model Management API methods

    /// List all available models
    pub async fn list_models(&self) -> Result<ModelList> {
        ModelsApi::list_models(&self.http_client).await
    }

    /// Get information about a specific model
    pub async fn show_model(&self, name: &str) -> Result<ModelInfo> {
        ModelsApi::show_model(&self.http_client, name).await
    }

    /// Get information about a specific model, with its whole vocabulary in the metadata
    ///
    /// Expect a large reply. The list of tensors that the server adds is not kept.
    pub async fn show_model_verbose(&self, name: &str) -> Result<ModelInfo> {
        let request = ShowRequest { name: name.to_string(), verbose: Some(true) };
        ModelsApi::show(&self.http_client, request).await
    }

    /// Pull a model from the registry
    pub async fn pull_model(&self, name: &str) -> Result<()> {
        ModelsApi::pull_model(&self.http_client, name, false).await
    }

    /// Pull a model with streaming progress updates
    ///
    /// Read the stream to its end: the model is there only after the update whose `status` is
    /// `success`, and dropping the stream earlier cancels the pull.
    pub async fn pull_model_stream(
        &self,
        name: &str,
    ) -> Result<impl tokio_stream::Stream<Item = Result<serde_json::Value>>> {
        ModelsApi::pull_model_stream(&self.http_client, name).await
    }

    /// Create a model from an existing model or from uploaded files
    ///
    /// The call returns when the model is ready. Large imports can outlast the client's timeout,
    /// so raise it or follow the work with [`create_stream`](Self::create_stream).
    ///
    /// ```rust,no_run
    /// # async fn run() -> ollama_rust_sdk::Result<()> {
    /// use ollama_rust_sdk::{CreateModelRequest, OllamaClient};
    ///
    /// let client = OllamaClient::from_env()?;
    /// let request = CreateModelRequest::new("mario")
    ///     .from_model("gemma4")
    ///     .system("You are Mario from Super Mario Bros.");
    /// client.create(request).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub async fn create(&self, request: CreateModelRequest) -> Result<ProgressUpdate> {
        ModelsApi::create(&self.http_client, request).await
    }

    /// Create a model and follow its progress
    ///
    /// The client's timeout covers the whole stream.
    pub async fn create_stream(&self, request: CreateModelRequest) -> Result<ProgressStream> {
        ModelsApi::create_stream(&self.http_client, request).await
    }

    /// Create a new model from a Modelfile, which current servers refuse
    #[deprecated(
        since = "0.3.0",
        note = "Ollama no longer accepts a Modelfile; use `create` with a `CreateModelRequest`"
    )]
    #[allow(deprecated)]
    pub async fn create_model(&self, name: &str, modelfile: &str) -> Result<()> {
        ModelsApi::create_model(&self.http_client, name, modelfile, false).await
    }

    /// Create a model from a Modelfile with progress updates, which current servers refuse
    #[deprecated(
        since = "0.3.0",
        note = "Ollama no longer accepts a Modelfile; use `create_stream` with a `CreateModelRequest`"
    )]
    #[allow(deprecated)]
    pub async fn create_model_stream(
        &self,
        name: &str,
        modelfile: &str,
    ) -> Result<impl tokio_stream::Stream<Item = Result<serde_json::Value>>> {
        ModelsApi::create_model_stream(&self.http_client, name, modelfile).await
    }

    /// Publish a model to its registry
    ///
    /// Pass a name such as `namespace/model:tag`, or a [`PushRequest`] for more control. The server
    /// must be signed in to an account that owns the namespace. Large models can outlast the
    /// client's timeout, so raise it or follow the work with
    /// [`push_model_stream`](Self::push_model_stream).
    pub async fn push_model<R: Into<PushRequest>>(&self, request: R) -> Result<ProgressUpdate> {
        ModelsApi::push(&self.http_client, request.into()).await
    }

    /// Publish a model to its registry and follow its progress
    ///
    /// The client's timeout covers the whole stream.
    pub async fn push_model_stream<R: Into<PushRequest>>(
        &self,
        request: R,
    ) -> Result<ProgressStream> {
        ModelsApi::push_stream(&self.http_client, request.into()).await
    }

    /// Copy a model
    ///
    /// The server copies what it has: parts of the model that were not pulled are left out.
    pub async fn copy_model(&self, source: &str, destination: &str) -> Result<()> {
        ModelsApi::copy_model(&self.http_client, source, destination).await
    }

    /// Delete a model
    pub async fn delete_model(&self, name: &str) -> Result<()> {
        ModelsApi::delete_model(&self.http_client, name).await
    }

    /// List currently running models
    pub async fn list_running_models(&self) -> Result<RunningModels> {
        ModelsApi::list_running_models(&self.http_client).await
    }

    // Compatible API methods

    /// Use the OpenAI-compatible endpoints
    ///
    /// ```rust,no_run
    /// # async fn run() -> ollama_rust_sdk::Result<()> {
    /// use ollama_rust_sdk::{
    ///     OllamaClient,
    ///     models::openai::{ChatCompletionMessage, ChatCompletionRequest},
    /// };
    ///
    /// let client = OllamaClient::from_env()?;
    /// let request = ChatCompletionRequest::new("gemma4")
    ///     .message(ChatCompletionMessage::user("Say hello in one sentence."));
    /// let completion = client.openai().chat_completion(request).await?;
    /// println!("{}", completion.message().and_then(|message| message.text()).unwrap_or_default());
    /// # Ok(())
    /// # }
    /// ```
    pub fn openai(&self) -> OpenAiApi {
        OpenAiApi::new(self.http_client.clone())
    }

    /// Use the Anthropic-compatible endpoint
    ///
    /// ```rust,no_run
    /// # async fn run() -> ollama_rust_sdk::Result<()> {
    /// use ollama_rust_sdk::{
    ///     OllamaClient,
    ///     models::anthropic::{InputMessage, MessagesRequest},
    /// };
    ///
    /// let client = OllamaClient::from_env()?;
    /// let request = MessagesRequest::new("gemma4", 1024)
    ///     .message(InputMessage::user("Say hello in one sentence."));
    /// println!("{}", client.anthropic().message(request).await?.text());
    /// # Ok(())
    /// # }
    /// ```
    pub fn anthropic(&self) -> AnthropicApi {
        AnthropicApi::new(self.http_client.clone())
    }

    // Decision API methods

    /// Classify, score or judge a state with a decision model
    ///
    /// Decision models such as `nimble` need Ollama 0.35.0 or later.
    ///
    /// ```rust,no_run
    /// # async fn run() -> ollama_rust_sdk::Result<()> {
    /// use ollama_rust_sdk::{
    ///     OllamaClient,
    ///     models::system_one::{Answer, Question, SystemOneRequest},
    /// };
    ///
    /// let client = OllamaClient::from_env()?;
    /// let request = SystemOneRequest::new("nimble", "Our checkout has returned 500 errors.")
    ///     .question("urgent", Question::noul("Does this need attention within the hour?"));
    /// let response = client.system_one(&request).await?;
    /// if let Some(Answer::Noul { noul, .. }) = response.answers.get("urgent") {
    ///     println!("urgent with a probability of {noul}");
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub async fn system_one(&self, request: &SystemOneRequest) -> Result<SystemOneResponse> {
        SystemOneApi::ask(&self.http_client, request).await
    }

    // Web API methods

    /// Search the web with Ollama's hosted search
    ///
    /// This needs a client from [`cloud`](Self::cloud); a local server answers with a 404 error.
    ///
    /// ```rust,no_run
    /// # async fn run() -> ollama_rust_sdk::Result<()> {
    /// use ollama_rust_sdk::OllamaClient;
    ///
    /// let client = OllamaClient::cloud_from_env()?;
    /// for result in client.web_search("what is ollama?").await?.results {
    ///     println!("{}: {}", result.title, result.url);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub async fn web_search<R: Into<WebSearchRequest>>(
        &self,
        request: R,
    ) -> Result<WebSearchResponse> {
        WebApi::search(&self.http_client, request.into()).await
    }

    /// Fetch one web page with Ollama's hosted fetch
    ///
    /// This needs a client from [`cloud`](Self::cloud); a local server answers with a 404 error.
    pub async fn web_fetch(&self, url: &str) -> Result<WebFetchResponse> {
        WebApi::fetch(&self.http_client, url).await
    }

    // Blob Management API methods

    /// Check if a blob exists
    pub async fn blob_exists(&self, digest: &str) -> Result<bool> {
        BlobsApi::blob_exists(&self.http_client, digest).await
    }

    /// Create/upload a blob
    ///
    /// `digest` is `sha256:` followed by the lowercase hex SHA-256 of `data`.
    pub async fn create_blob(&self, digest: &str, data: Vec<u8>) -> Result<()> {
        BlobsApi::create_blob(&self.http_client, digest, data).await
    }
}

/// Builder for embedding requests
#[derive(Debug)]
pub struct EmbedRequestBuilder {
    http_client: Arc<HttpClient>,
    request: EmbedRequest,
}

impl EmbedRequestBuilder {
    fn new(http_client: Arc<HttpClient>) -> Self {
        Self { http_client, request: EmbedRequest::default() }
    }

    /// Set the model to use for embeddings
    pub fn model<S: Into<String>>(mut self, model: S) -> Self {
        self.request.model = model.into();
        self
    }

    /// Set the input text(s) to embed
    pub fn input<I>(mut self, input: I) -> Self
    where
        I: Into<crate::models::embedding::EmbedInput>,
    {
        self.request.input = input.into();
        self
    }

    /// Set additional options
    pub fn options(mut self, options: crate::models::common::Options) -> Self {
        self.request.options = Some(options);
        self
    }

    /// Set keep alive duration
    pub fn keep_alive(mut self, keep_alive: crate::models::common::KeepAlive) -> Self {
        self.request.keep_alive = Some(keep_alive);
        self
    }

    /// Enable/disable truncation
    pub fn truncate(mut self, truncate: bool) -> Self {
        self.request.truncate = Some(truncate);
        self
    }

    /// Set the number of dimensions to return, for models that support shorter embeddings
    pub fn dimensions(mut self, dimensions: u32) -> Self {
        self.request.dimensions = Some(dimensions);
        self
    }

    /// Send the embedding request
    pub async fn send(self) -> Result<crate::models::embedding::EmbedResponse> {
        EmbeddingsApi::embed(&self.http_client, self.request).await
    }
}

fn parse_env_headers(raw: &str) -> Result<Vec<(String, String)>> {
    if raw.trim().is_empty() {
        return Ok(Vec::new());
    }

    let value: Value = serde_json::from_str(raw).map_err(|err| {
        OllamaError::ConfigError(format!("OLLAMA_API_HEADERS must be a JSON object: {err}"))
    })?;

    let obj = value.as_object().ok_or_else(|| {
        OllamaError::ConfigError("OLLAMA_API_HEADERS must be a JSON object".to_string())
    })?;

    let mut headers = Vec::with_capacity(obj.len());
    for (key, value) in obj {
        let header_value = match value {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        };

        if key.is_empty() {
            continue;
        }

        headers.push((key.clone(), header_value));
    }

    Ok(headers)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::common::{KeepAlive, Options};
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{method, path},
    };

    #[test]
    fn test_client_creation() {
        let client = OllamaClient::new("http://localhost:11434");
        assert!(client.is_ok());
    }

    #[test]
    fn test_client_creation_with_https() {
        let client = OllamaClient::new("https://api.example.com:8080");
        assert!(client.is_ok());
    }

    #[test]
    fn test_client_with_invalid_url() {
        let client = OllamaClient::new("invalid-url");
        assert!(client.is_err());
    }

    #[test]
    fn parse_headers_handles_json_objects() {
        let raw = r#"{"X-Test":"value","x-Second":"two"}"#;
        let headers = parse_env_headers(raw).expect("headers");
        assert!(headers.contains(&("X-Test".to_string(), "value".to_string())));
        assert!(headers.contains(&("x-Second".to_string(), "two".to_string())));
    }

    #[test]
    fn a_hosted_client_needs_a_key() {
        assert!(matches!(OllamaClient::cloud("  "), Err(OllamaError::ConfigError(_))));
    }

    #[test]
    fn test_client_with_empty_url() {
        let client = OllamaClient::new("");
        assert!(client.is_err());
    }

    #[test]
    fn test_client_with_config() {
        let config = ClientConfig::default();
        let client = OllamaClient::with_config(config);
        assert!(client.is_ok());
    }

    #[test]
    fn test_client_config_access() {
        let client = OllamaClient::new("http://localhost:11434").unwrap();
        let config = client.config();

        assert_eq!(config.base_url.as_str(), "http://localhost:11434/");
        assert!(config.timeout.as_secs() > 0);
        assert_ne!(config.user_agent, "");
    }

    #[tokio::test]
    async fn test_health_check_success() {
        let mock_server = MockServer::start().await;

        Mock::given(method("GET"))
            .and(path(""))
            .respond_with(ResponseTemplate::new(200))
            .mount(&mock_server)
            .await;

        let client = OllamaClient::new(mock_server.uri()).unwrap();
        let is_healthy = client.health().await.unwrap();

        assert!(is_healthy);
    }

    #[tokio::test]
    async fn test_health_check_failure() {
        let mock_server = MockServer::start().await;

        Mock::given(method("GET"))
            .and(path(""))
            .respond_with(ResponseTemplate::new(500))
            .mount(&mock_server)
            .await;

        let client = OllamaClient::new(mock_server.uri()).unwrap();
        let is_healthy = client.health().await.unwrap();

        assert!(!is_healthy);
    }

    #[tokio::test]
    async fn test_health_check_network_error() {
        let client = OllamaClient::new("http://nonexistent.example.com:12345").unwrap();
        let is_healthy = client.health().await.unwrap();

        // Should return false on network errors
        assert!(!is_healthy);
    }

    #[tokio::test]
    async fn test_version_success() {
        let mock_server = MockServer::start().await;

        let version_response = r#"{"version":"0.1.0"}"#;

        Mock::given(method("GET"))
            .and(path("/api/version"))
            .respond_with(ResponseTemplate::new(200).set_body_string(version_response))
            .mount(&mock_server)
            .await;

        let client = OllamaClient::new(mock_server.uri()).unwrap();
        let version = client.version().await.unwrap();

        assert_eq!(version["version"], "0.1.0");
    }

    #[tokio::test]
    async fn test_version_invalid_json() {
        let mock_server = MockServer::start().await;

        Mock::given(method("GET"))
            .and(path("/api/version"))
            .respond_with(ResponseTemplate::new(200).set_body_string("invalid json"))
            .mount(&mock_server)
            .await;

        let client = OllamaClient::new(mock_server.uri()).unwrap();
        let result = client.version().await;

        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), OllamaError::InvalidResponse(_)));
    }

    #[tokio::test]
    async fn test_version_reports_an_error_status() {
        let mock_server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/version"))
            .respond_with(ResponseTemplate::new(401).set_body_string(r#"{"error":"unauthorized"}"#))
            .mount(&mock_server)
            .await;

        let client = OllamaClient::new(mock_server.uri()).unwrap();
        assert!(matches!(
            client.version().await,
            Err(OllamaError::ServerError { status: 401, .. })
        ));
    }

    #[test]
    fn test_generate_builder_creation() {
        let client = OllamaClient::new("http://localhost:11434").unwrap();
        let builder = client.generate();

        // Should create builder without errors
        drop(builder);
    }

    #[test]
    fn test_chat_builder_creation() {
        let client = OllamaClient::new("http://localhost:11434").unwrap();
        let builder = client.chat();

        // Should create builder without errors
        drop(builder);
    }

    #[test]
    fn test_embed_builder() {
        let config = ClientConfig::default();
        let http_client = Arc::new(HttpClient::new(config).unwrap());

        let builder = EmbedRequestBuilder::new(http_client)
            .model("test-model")
            .input("test text")
            .truncate(true);

        assert_eq!(builder.request.model, "test-model");
        assert_eq!(builder.request.truncate, Some(true));
    }

    #[test]
    fn test_embed_builder_with_options() {
        let config = ClientConfig::default();
        let http_client = Arc::new(HttpClient::new(config).unwrap());

        let options = Options::default();
        let keep_alive = KeepAlive::Duration("30s".to_string());

        let builder = EmbedRequestBuilder::new(http_client)
            .model("embedding-model")
            .input(vec!["text1".to_string(), "text2".to_string()])
            .options(options)
            .keep_alive(keep_alive)
            .truncate(false);

        assert_eq!(builder.request.model, "embedding-model");
        assert_eq!(builder.request.truncate, Some(false));
        assert!(builder.request.options.is_some());
        assert!(builder.request.keep_alive.is_some());
    }

    #[test]
    fn test_embed_builder_with_different_input_types() {
        let config = ClientConfig::default();
        let http_client = Arc::new(HttpClient::new(config).unwrap());

        // Test with string input
        let builder1 =
            EmbedRequestBuilder::new(http_client.clone()).model("test-model").input("single text");

        // Test with vec input
        let builder2 = EmbedRequestBuilder::new(http_client)
            .model("test-model")
            .input(vec!["text1".to_string(), "text2".to_string()]);

        assert_eq!(builder1.request.model, "test-model");
        assert_eq!(builder2.request.model, "test-model");
    }

    #[test]
    fn test_client_builder_methods() {
        let client = OllamaClient::new("http://localhost:11434").unwrap();

        // Test that builders can be created
        let _generate_builder = client.generate();
        let _chat_builder = client.chat();
        let _embed_builder = client.embed();
    }

    #[test]
    fn test_client_clone() {
        let client1 = OllamaClient::new("http://localhost:11434").unwrap();
        let client2 = client1.clone();

        // Both clients should have the same configuration
        assert_eq!(client1.config().base_url, client2.config().base_url);
        assert_eq!(client1.config().timeout, client2.config().timeout);
    }

    #[tokio::test]
    async fn test_list_models_delegation() {
        let mock_server = MockServer::start().await;

        Mock::given(method("GET"))
            .and(path("/api/tags"))
            .respond_with(ResponseTemplate::new(200).set_body_string(r#"{"models":[]}"#))
            .mount(&mock_server)
            .await;

        let client = OllamaClient::new(mock_server.uri()).unwrap();
        let result = client.list_models().await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_show_model_delegation() {
        let mock_server = MockServer::start().await;

        Mock::given(method("POST"))
            .and(path("/api/show"))
            .respond_with(
                ResponseTemplate::new(200).set_body_string(r#"{"modelfile": "FROM test"}"#),
            )
            .mount(&mock_server)
            .await;

        let client = OllamaClient::new(mock_server.uri()).unwrap();
        let result = client.show_model("test-model").await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_blob_exists_delegation() {
        let mock_server = MockServer::start().await;
        let digest = "sha256:test";

        Mock::given(method("HEAD"))
            .and(path(format!("/api/blobs/{digest}")))
            .respond_with(ResponseTemplate::new(200))
            .mount(&mock_server)
            .await;

        let client = OllamaClient::new(mock_server.uri()).unwrap();
        let result = client.blob_exists(digest).await;

        assert!(result.is_ok());
        assert!(result.unwrap());
    }

    #[tokio::test]
    async fn test_create_blob_delegation() {
        let mock_server = MockServer::start().await;
        let digest = "sha256:test";
        let data = b"test data".to_vec();

        Mock::given(method("POST"))
            .and(path(format!("/api/blobs/{digest}")))
            .respond_with(ResponseTemplate::new(201))
            .mount(&mock_server)
            .await;

        let client = OllamaClient::new(mock_server.uri()).unwrap();
        let result = client.create_blob(digest, data).await;

        assert!(result.is_ok());
    }
}
