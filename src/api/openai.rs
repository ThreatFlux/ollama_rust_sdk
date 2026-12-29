//! OpenAI-compatible API implementation

use crate::{
    error::{OllamaError, Result},
    models::{
        openai::{
            ChatCompletion, ChatCompletionChunk, ChatCompletionRequest, CompatibleModel,
            CompatibleModelList, Completion, CompletionRequest, EmbeddingList, EmbeddingsRequest,
        },
        responses::{ResponsesEvent, ResponsesRequest, ResponsesResponse},
    },
    streaming::sse::{End, EventStream},
    utils::http::{HttpClient, expect_success, read_json},
};
use reqwest::Response;
use serde::Serialize;
use std::sync::Arc;

/// Client for the OpenAI-compatible endpoints, from
/// [`OllamaClient::openai`](crate::OllamaClient::openai)
///
/// Prefer the native endpoints for new code. These serve programs that already speak OpenAI's
/// format, and Ollama supports only part of it.
#[derive(Debug, Clone)]
pub struct OpenAiApi {
    pub(super) http_client: Arc<HttpClient>,
}

impl OpenAiApi {
    pub(crate) const fn new(http_client: Arc<HttpClient>) -> Self {
        Self { http_client }
    }

    pub(super) async fn post<T: Serialize + Sync>(
        &self,
        path: &str,
        request: &T,
    ) -> Result<Response> {
        self.http_client.post(path).json(request).send().await
    }

    /// Complete a chat
    ///
    /// # Errors
    /// Returns an error if the HTTP request fails or the server returns an error.
    pub async fn chat_completion(
        &self,
        mut request: ChatCompletionRequest,
    ) -> Result<ChatCompletion> {
        request.stream = Some(false);
        read_json(self.post("v1/chat/completions", &request).await?).await
    }

    /// Complete a chat, piece by piece
    ///
    /// # Errors
    /// Returns an error if the HTTP request fails or the server returns an error.
    pub async fn chat_completion_stream(
        &self,
        mut request: ChatCompletionRequest,
    ) -> Result<EventStream<ChatCompletionChunk>> {
        request.stream = Some(true);
        let response = expect_success(self.post("v1/chat/completions", &request).await?).await?;
        Ok(EventStream::new(response.bytes_stream(), End::Marker))
    }

    /// Complete a text
    ///
    /// # Errors
    /// Returns an error if the HTTP request fails or the server returns an error.
    pub async fn completion(&self, mut request: CompletionRequest) -> Result<Completion> {
        request.stream = Some(false);
        read_json(self.post("v1/completions", &request).await?).await
    }

    /// Complete a text, piece by piece
    ///
    /// # Errors
    /// Returns an error if the HTTP request fails or the server returns an error.
    pub async fn completion_stream(
        &self,
        mut request: CompletionRequest,
    ) -> Result<EventStream<Completion>> {
        request.stream = Some(true);
        let response = expect_success(self.post("v1/completions", &request).await?).await?;
        Ok(EventStream::new(response.bytes_stream(), End::Marker))
    }

    /// Embed one or more texts
    ///
    /// # Errors
    /// Returns an error if the HTTP request fails or the server returns an error.
    pub async fn embeddings(&self, request: &EmbeddingsRequest) -> Result<EmbeddingList> {
        read_json(self.post("v1/embeddings", request).await?).await
    }

    /// List the models that the server offers
    ///
    /// # Errors
    /// Returns an error if the HTTP request fails or the server returns an error.
    pub async fn models(&self) -> Result<CompatibleModelList> {
        read_json(self.http_client.get("v1/models").await?).await
    }

    /// Get one model
    ///
    /// # Errors
    /// Returns an error if the HTTP request fails or the server returns an error.
    pub async fn model(&self, name: &str) -> Result<CompatibleModel> {
        read_json(self.http_client.get(&model_path(name)?).await?).await
    }

    /// Get a response
    ///
    /// # Errors
    /// Returns an error if the HTTP request fails or the server returns an error.
    pub async fn response(&self, mut request: ResponsesRequest) -> Result<ResponsesResponse> {
        request.stream = Some(false);
        read_json(self.post("v1/responses", &request).await?).await
    }

    /// Get a response, event by event
    ///
    /// The stream ends with a `response.completed`, `response.failed` or `response.incomplete` event.
    /// The last two are items like any other and not errors, because they carry the output so far.
    /// Check the type of the final event before you use the text:
    ///
    /// ```no_run
    /// use futures_util::StreamExt;
    /// use ollama_rust_sdk::{OllamaClient, OllamaError, Result, models::responses::ResponsesRequest};
    ///
    /// async fn answer(client: &OllamaClient, request: ResponsesRequest) -> Result<String> {
    ///     let mut events = client.openai().response_stream(request).await?;
    ///     let mut last = None;
    ///     while let Some(event) = events.next().await {
    ///         // Transport errors, and a stream without a final event
    ///         last = Some(event?);
    ///     }
    ///     // The final event, which tells whether the text can be used
    ///     let last = last.unwrap_or_default();
    ///     let Some(response) = last.response else {
    ///         return Err(OllamaError::InvalidResponse("no response in the final event".to_string()));
    ///     };
    ///     match last.event_type.as_str() {
    ///         "response.completed" => Ok(response.output_text()),
    ///         "response.incomplete" => Err(OllamaError::StreamError(format!(
    ///             "the reply is incomplete: {:?}",
    ///             response.incomplete_details
    ///         ))),
    ///         _ => Err(OllamaError::StreamError(format!("the reply failed: {:?}", response.error))),
    ///     }
    /// }
    /// ```
    ///
    /// # Errors
    /// Returns an error if the HTTP request fails or the server returns an error.
    pub async fn response_stream(
        &self,
        mut request: ResponsesRequest,
    ) -> Result<EventStream<ResponsesEvent>> {
        request.stream = Some(true);
        let response = expect_success(self.post("v1/responses", &request).await?).await?;
        Ok(EventStream::new(response.bytes_stream(), End::Event(ResponsesEvent::is_final)))
    }
}

/// Build a model's path, with its name encoded as one segment.
fn model_path(name: &str) -> Result<String> {
    if name.is_empty() {
        return Err(OllamaError::InvalidModelName("the name is empty".to_string()));
    }
    let mut url = url::Url::parse("http://localhost/v1/models")?;
    url.path_segments_mut().expect("an HTTP URL has segments").push(name);
    Ok(url.path().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_names_stay_one_segment() {
        assert_eq!(model_path("gemma4:31b").unwrap(), "/v1/models/gemma4:31b");
        assert_eq!(model_path("example/mario?x").unwrap(), "/v1/models/example%2Fmario%3Fx");
        assert!(model_path("").is_err());
    }
}
