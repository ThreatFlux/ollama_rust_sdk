//! Anthropic-compatible API implementation

use crate::{
    error::Result,
    models::anthropic::{MessagesEvent, MessagesRequest, MessagesResponse},
    streaming::sse::{End, EventStream},
    utils::http::{HttpClient, expect_success, read_json},
};
use reqwest::Response;
use std::sync::Arc;

/// Version of Anthropic's API that Ollama asks clients to name.
const API_VERSION: &str = "2023-06-01";

/// Client for the Anthropic-compatible endpoint, from
/// [`OllamaClient::anthropic`](crate::OllamaClient::anthropic)
///
/// Prefer the native endpoints for new code. This one serves programs that already speak
/// Anthropic's format, and Ollama supports only part of it.
#[derive(Debug, Clone)]
pub struct AnthropicApi {
    http_client: Arc<HttpClient>,
}

impl AnthropicApi {
    pub(crate) const fn new(http_client: Arc<HttpClient>) -> Self {
        Self { http_client }
    }

    async fn post(&self, request: &MessagesRequest) -> Result<Response> {
        self.http_client
            .post("v1/messages")
            .header("anthropic-version", API_VERSION)
            .json(request)
            .send()
            .await
    }

    /// Get a message
    ///
    /// # Errors
    /// Returns an error if the HTTP request fails or the server returns an error.
    pub async fn message(&self, mut request: MessagesRequest) -> Result<MessagesResponse> {
        request.stream = Some(false);
        read_json(self.post(&request).await?).await
    }

    /// Get a message, event by event
    ///
    /// # Errors
    /// Returns an error if the HTTP request fails or the server returns an error.
    pub async fn message_stream(
        &self,
        mut request: MessagesRequest,
    ) -> Result<EventStream<MessagesEvent>> {
        request.stream = Some(true);
        let response = expect_success(self.post(&request).await?).await?;
        Ok(EventStream::new(
            response.bytes_stream(),
            End::Event(|event| matches!(event, MessagesEvent::MessageStop)),
        ))
    }
}
