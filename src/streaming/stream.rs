//! Streaming response types

use crate::{
    error::Result,
    models::{chat::ChatResponse, generation::GenerateResponse},
};
use futures_util::Stream;
use std::pin::Pin;
use std::task::{Context, Poll};
use tokio_stream::StreamExt;

/// Stream chunk that can contain either data or an error
pub type StreamChunk<T> = Result<T>;

/// Generate response stream
pub struct GenerateStream {
    inner: Pin<Box<dyn Stream<Item = StreamChunk<GenerateResponse>> + Send>>,
}

impl GenerateStream {
    /// Create a new generate stream
    pub fn new(stream: Pin<Box<dyn Stream<Item = StreamChunk<GenerateResponse>> + Send>>) -> Self {
        Self { inner: stream }
    }

    /// Collect all responses into a single response
    ///
    /// Text, thinking and log probabilities are joined. Everything else comes from the final
    /// response.
    pub async fn collect_response(mut self) -> Result<GenerateResponse> {
        let mut final_response = None;
        let mut full_text = String::new();
        let mut thinking = String::new();
        let mut logprobs = Vec::new();

        while let Some(chunk) = self.next().await {
            let mut response = chunk?;
            full_text.push_str(&response.response);
            thinking.push_str(response.thinking.as_deref().unwrap_or_default());
            logprobs.extend(response.logprobs.take().unwrap_or_default());

            if response.done {
                response.response = full_text;
                response.thinking = (!thinking.is_empty()).then_some(thinking);
                response.logprobs = (!logprobs.is_empty()).then_some(logprobs);
                final_response = Some(response);
                break;
            }
        }

        final_response.ok_or_else(|| {
            crate::error::OllamaError::StreamError(
                "Stream ended without final response".to_string(),
            )
        })
    }
}

impl Stream for GenerateStream {
    type Item = StreamChunk<GenerateResponse>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.inner.as_mut().poll_next(cx)
    }
}

/// Chat response stream
pub struct ChatStream {
    inner: Pin<Box<dyn Stream<Item = StreamChunk<ChatResponse>> + Send>>,
}

impl ChatStream {
    /// Create a new chat stream
    pub fn new(stream: Pin<Box<dyn Stream<Item = StreamChunk<ChatResponse>> + Send>>) -> Self {
        Self { inner: stream }
    }

    /// Collect all responses into a single response
    ///
    /// Content, thinking and log probabilities are joined. Tool calls are gathered in the order they
    /// arrived, because models usually send them before the final message. Everything else comes
    /// from the final response.
    pub async fn collect_response(mut self) -> Result<ChatResponse> {
        let mut final_response = None;
        let mut full_content = String::new();
        let mut thinking = String::new();
        let mut logprobs = Vec::new();
        let mut tool_calls = Vec::new();

        while let Some(chunk) = self.next().await {
            let mut response = chunk?;
            full_content.push_str(&response.message.content);
            thinking.push_str(response.message.thinking.as_deref().unwrap_or_default());
            tool_calls.extend(response.message.tool_calls.take().unwrap_or_default());
            logprobs.extend(response.logprobs.take().unwrap_or_default());

            if response.done {
                response.message.content = full_content;
                response.message.thinking = (!thinking.is_empty()).then_some(thinking);
                response.message.tool_calls = (!tool_calls.is_empty()).then_some(tool_calls);
                response.logprobs = (!logprobs.is_empty()).then_some(logprobs);
                final_response = Some(response);
                break;
            }
        }

        final_response.ok_or_else(|| {
            crate::error::OllamaError::StreamError(
                "Stream ended without final response".to_string(),
            )
        })
    }
}

impl Stream for ChatStream {
    type Item = StreamChunk<ChatResponse>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.inner.as_mut().poll_next(cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::OllamaError;
    use crate::models::{chat::*, generation::GenerateResponse};
    use futures_util::stream;
    use tokio_stream::StreamExt;

    #[tokio::test]
    async fn test_generate_stream_creation() {
        let mock_stream = stream::empty::<StreamChunk<GenerateResponse>>();
        let generate_stream = GenerateStream::new(Box::pin(mock_stream));

        // Just test that we can create the stream without errors
        drop(generate_stream);
    }

    #[tokio::test]
    async fn test_chat_stream_creation() {
        let mock_stream = stream::empty::<StreamChunk<ChatResponse>>();
        let chat_stream = ChatStream::new(Box::pin(mock_stream));

        // Just test that we can create the stream without errors
        drop(chat_stream);
    }

    #[tokio::test]
    async fn test_generate_stream_collect_single_response() {
        let response = GenerateResponse {
            model: "test-model".to_string(),
            response: "Hello world".to_string(),
            done: true,
            context: Some(vec![1, 2, 3]),
            total_duration: Some(1000),
            load_duration: Some(100),
            prompt_eval_count: Some(5),
            prompt_eval_duration: Some(200),
            eval_count: Some(10),
            eval_duration: Some(300),
            ..Default::default()
        };

        let mock_stream = stream::iter(vec![Ok(response.clone())]);
        let generate_stream = GenerateStream::new(Box::pin(mock_stream));

        let collected = generate_stream.collect_response().await.unwrap();

        assert_eq!(collected.model, "test-model");
        assert_eq!(collected.response, "Hello world");
        assert!(collected.done);
        assert_eq!(collected.context, Some(vec![1, 2, 3]));
        assert_eq!(collected.total_duration, Some(1000));
    }

    #[tokio::test]
    async fn test_generate_stream_collect_multiple_chunks() {
        let chunk1 = GenerateResponse {
            model: "test-model".to_string(),
            response: "Hello".to_string(),
            done: false,
            ..Default::default()
        };

        let chunk2 = GenerateResponse {
            model: "test-model".to_string(),
            response: " world".to_string(),
            done: false,
            ..Default::default()
        };

        let final_chunk = GenerateResponse {
            model: "test-model".to_string(),
            response: "!".to_string(),
            done: true,
            context: Some(vec![1, 2, 3]),
            total_duration: Some(1000),
            load_duration: Some(100),
            prompt_eval_count: Some(5),
            prompt_eval_duration: Some(200),
            eval_count: Some(15),
            eval_duration: Some(800),
            ..Default::default()
        };

        let mock_stream = stream::iter(vec![Ok(chunk1), Ok(chunk2), Ok(final_chunk)]);
        let generate_stream = GenerateStream::new(Box::pin(mock_stream));

        let collected = generate_stream.collect_response().await.unwrap();

        assert_eq!(collected.model, "test-model");
        assert_eq!(collected.response, "Hello world!");
        assert!(collected.done);
        assert_eq!(collected.context, Some(vec![1, 2, 3]));
        assert_eq!(collected.total_duration, Some(1000));
        assert_eq!(collected.eval_count, Some(15));
    }

    #[tokio::test]
    async fn test_generate_stream_collect_with_error() {
        let chunk = GenerateResponse {
            model: "test-model".to_string(),
            response: "Hello".to_string(),
            done: false,
            ..Default::default()
        };

        let error = OllamaError::StreamError("Connection lost".to_string());

        let mock_stream = stream::iter(vec![Ok(chunk), Err(error)]);
        let generate_stream = GenerateStream::new(Box::pin(mock_stream));

        let result = generate_stream.collect_response().await;
        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), OllamaError::StreamError(_)));
    }

    #[tokio::test]
    async fn test_generate_stream_collect_empty_stream() {
        let mock_stream = stream::empty::<StreamChunk<GenerateResponse>>();
        let generate_stream = GenerateStream::new(Box::pin(mock_stream));

        let result = generate_stream.collect_response().await;
        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), OllamaError::StreamError(_)));
    }

    #[tokio::test]
    async fn test_chat_stream_collect_single_response() {
        let response = ChatResponse {
            model: "test-model".to_string(),
            message: ChatMessage {
                role: MessageRole::Assistant,
                content: "Hello world".to_string(),
                ..Default::default()
            },
            done: true,
            total_duration: Some(1000),
            load_duration: Some(100),
            prompt_eval_count: Some(5),
            prompt_eval_duration: Some(200),
            eval_count: Some(10),
            eval_duration: Some(300),
            ..Default::default()
        };

        let mock_stream = stream::iter(vec![Ok(response.clone())]);
        let chat_stream = ChatStream::new(Box::pin(mock_stream));

        let collected = chat_stream.collect_response().await.unwrap();

        assert_eq!(collected.model, "test-model");
        assert_eq!(collected.message.content, "Hello world");
        assert!(matches!(collected.message.role, MessageRole::Assistant));
        assert!(collected.done);
    }

    #[tokio::test]
    async fn test_chat_stream_collect_multiple_chunks() {
        let chunk1 = ChatResponse {
            model: "test-model".to_string(),
            message: ChatMessage {
                role: MessageRole::Assistant,
                content: "Hello".to_string(),
                ..Default::default()
            },
            done: false,
            ..Default::default()
        };

        let chunk2 = ChatResponse {
            model: "test-model".to_string(),
            message: ChatMessage {
                role: MessageRole::Assistant,
                content: " world".to_string(),
                images: Some(vec!["image1".to_string()]),
                ..Default::default()
            },
            done: false,
            ..Default::default()
        };

        let final_chunk = ChatResponse {
            model: "test-model".to_string(),
            message: ChatMessage {
                role: MessageRole::Assistant,
                content: "!".to_string(),
                images: Some(vec!["image2".to_string()]),
                tool_call_id: Some("call123".to_string()),
                ..Default::default()
            },
            done: true,
            total_duration: Some(1500),
            load_duration: Some(150),
            prompt_eval_count: Some(8),
            prompt_eval_duration: Some(300),
            eval_count: Some(20),
            eval_duration: Some(1000),
            ..Default::default()
        };

        let mock_stream = stream::iter(vec![Ok(chunk1), Ok(chunk2), Ok(final_chunk.clone())]);
        let chat_stream = ChatStream::new(Box::pin(mock_stream));

        let collected = chat_stream.collect_response().await.unwrap();

        assert_eq!(collected.model, "test-model");
        assert_eq!(collected.message.content, "Hello world!");
        assert_eq!(collected.message.images, Some(vec!["image2".to_string()]));
        assert_eq!(collected.message.tool_call_id, Some("call123".to_string()));
        assert!(collected.done);
        assert_eq!(collected.total_duration, Some(1500));
    }

    #[tokio::test]
    async fn test_chat_stream_collect_with_error() {
        let chunk = ChatResponse {
            model: "test-model".to_string(),
            message: ChatMessage {
                role: MessageRole::Assistant,
                content: "Hello".to_string(),
                ..Default::default()
            },
            done: false,
            ..Default::default()
        };

        let error = OllamaError::StreamError("Connection lost".to_string());

        let mock_stream = stream::iter(vec![Ok(chunk), Err(error)]);
        let chat_stream = ChatStream::new(Box::pin(mock_stream));

        let result = chat_stream.collect_response().await;
        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), OllamaError::StreamError(_)));
    }

    #[tokio::test]
    async fn test_chat_stream_collect_empty_stream() {
        let mock_stream = stream::empty::<StreamChunk<ChatResponse>>();
        let chat_stream = ChatStream::new(Box::pin(mock_stream));

        let result = chat_stream.collect_response().await;
        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), OllamaError::StreamError(_)));
    }

    #[tokio::test]
    async fn test_generate_stream_as_stream_trait() {
        let response1 = GenerateResponse {
            model: "test-model".to_string(),
            response: "chunk1".to_string(),
            done: false,
            ..Default::default()
        };

        let response2 = GenerateResponse {
            model: "test-model".to_string(),
            response: "chunk2".to_string(),
            done: true,
            context: Some(vec![1, 2, 3]),
            total_duration: Some(1000),
            load_duration: Some(100),
            prompt_eval_count: Some(5),
            prompt_eval_duration: Some(200),
            eval_count: Some(10),
            eval_duration: Some(300),
            ..Default::default()
        };

        let mock_stream = stream::iter(vec![Ok(response1), Ok(response2)]);
        let mut generate_stream = GenerateStream::new(Box::pin(mock_stream));

        let first_item = generate_stream.next().await.unwrap().unwrap();
        assert_eq!(first_item.response, "chunk1");
        assert!(!first_item.done);

        let second_item = generate_stream.next().await.unwrap().unwrap();
        assert_eq!(second_item.response, "chunk2");
        assert!(second_item.done);

        let third_item = generate_stream.next().await;
        assert!(third_item.is_none());
    }

    #[tokio::test]
    async fn test_chat_stream_as_stream_trait() {
        let response1 = ChatResponse {
            model: "test-model".to_string(),
            message: ChatMessage {
                role: MessageRole::Assistant,
                content: "chunk1".to_string(),
                ..Default::default()
            },
            done: false,
            ..Default::default()
        };

        let response2 = ChatResponse {
            model: "test-model".to_string(),
            message: ChatMessage {
                role: MessageRole::Assistant,
                content: "chunk2".to_string(),
                ..Default::default()
            },
            done: true,
            total_duration: Some(1500),
            load_duration: Some(150),
            prompt_eval_count: Some(8),
            prompt_eval_duration: Some(300),
            eval_count: Some(20),
            eval_duration: Some(1000),
            ..Default::default()
        };

        let mock_stream = stream::iter(vec![Ok(response1), Ok(response2)]);
        let mut chat_stream = ChatStream::new(Box::pin(mock_stream));

        let first_item = chat_stream.next().await.unwrap().unwrap();
        assert_eq!(first_item.message.content, "chunk1");
        assert!(!first_item.done);

        let second_item = chat_stream.next().await.unwrap().unwrap();
        assert_eq!(second_item.message.content, "chunk2");
        assert!(second_item.done);

        let third_item = chat_stream.next().await;
        assert!(third_item.is_none());
    }

    fn chat_records(records: &[serde_json::Value]) -> ChatStream {
        let records: Vec<StreamChunk<ChatResponse>> = records
            .iter()
            .map(|record| Ok(serde_json::from_value(record.clone()).unwrap()))
            .collect();
        ChatStream::new(Box::pin(stream::iter(records)))
    }

    #[tokio::test]
    async fn collecting_joins_thinking_and_leaves_it_unset_without_any() {
        let chat = chat_records(&[
            serde_json::json!({"model": "qwen3", "done": false,
                "message": {"role": "assistant", "content": "", "thinking": "Two "}}),
            serde_json::json!({"model": "qwen3", "done": false,
                "message": {"role": "assistant", "content": "", "thinking": "primes."}}),
            serde_json::json!({"model": "qwen3", "done": true,
                "message": {"role": "assistant", "content": "5"}}),
        ]);
        let collected = chat.collect_response().await.unwrap();
        assert_eq!(collected.thinking(), Some("Two primes."));
        assert_eq!(collected.content(), "5");

        let generate = |thinking: Option<&str>| {
            let records = [
                GenerateResponse {
                    thinking: thinking.map(str::to_string),
                    ..GenerateResponse::default()
                },
                GenerateResponse {
                    response: "5".to_string(),
                    done: true,
                    ..GenerateResponse::default()
                },
            ];
            GenerateStream::new(Box::pin(stream::iter(records.map(Ok)))).collect_response()
        };
        assert_eq!(generate(Some("hm")).await.unwrap().thinking.as_deref(), Some("hm"));
        assert_eq!(generate(None).await.unwrap().thinking, None);
    }

    #[tokio::test]
    async fn collecting_a_chat_keeps_tool_calls_sent_before_the_final_message() {
        let call = |city: &str| serde_json::json!({"function": {"name": "get_temperature", "arguments": {"city": city}}});
        let record = |tool_calls: Vec<serde_json::Value>, done: bool| {
            serde_json::json!({
                "model": "qwen3",
                "created_at": "2025-10-26T17:15:24.097767Z",
                "message": {"role": "assistant", "content": "", "tool_calls": tool_calls},
                "done": done
            })
        };
        let collected = chat_records(&[
            record(vec![call("New York")], false),
            record(vec![call("London"), call("London")], false),
            serde_json::json!({
                "model": "qwen3",
                "created_at": "2025-10-26T17:15:25.097767Z",
                "message": {"role": "assistant", "content": ""},
                "done": true,
                "done_reason": "stop"
            }),
        ])
        .collect_response()
        .await
        .unwrap();

        let cities: Vec<_> = collected
            .tool_calls()
            .unwrap()
            .iter()
            .map(|call| call.function.arguments["city"].as_str().unwrap())
            .collect();
        assert_eq!(cities, ["New York", "London", "London"]);

        let final_only = chat_records(&[record(vec![call("Paris")], true)]);
        assert_eq!(final_only.collect_response().await.unwrap().tool_calls().unwrap().len(), 1);

        let without_calls = chat_records(&[record(vec![], true)]);
        assert!(!without_calls.collect_response().await.unwrap().has_tool_calls());
    }
}
