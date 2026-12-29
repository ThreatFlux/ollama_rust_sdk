//! Server-sent events, the format of the OpenAI and Anthropic compatible streams

use super::{lines::Lines, ndjson::error_message};
use crate::error::{OllamaError, Result};
use futures_util::Stream;
use serde::de::DeserializeOwned;
use std::{
    fmt::Display,
    pin::Pin,
    task::{Context, Poll, ready},
};

/// Data that ends an OpenAI-compatible stream.
const DONE: &[u8] = b"[DONE]";

/// Typed events of a compatible endpoint, as they arrive
///
/// The stream ends after its last event or its first error. A stream that the server closes before
/// the last event ends with an error. Dropping the stream closes the request.
pub struct EventStream<T> {
    inner: Pin<Box<dyn Stream<Item = Result<T>> + Send>>,
}

impl<T: DeserializeOwned + 'static> EventStream<T> {
    /// Decode a response body, whose last event is `[DONE]` or one that matches `is_final`.
    pub(crate) fn new<S, B, E>(body: S, is_final: fn(&T) -> bool) -> Self
    where
        S: Stream<Item = std::result::Result<B, E>> + Send + Unpin + 'static,
        B: AsRef<[u8]>,
        E: Display,
    {
        Self {
            inner: Box::pin(Events {
                lines: Lines::new(body),
                data: None,
                is_final,
                finished: false,
            }),
        }
    }
}

impl<T> Stream for EventStream<T> {
    type Item = Result<T>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.inner.as_mut().poll_next(cx)
    }
}

struct Events<S, T> {
    lines: Lines<S>,
    /// Data lines of the event being read.
    data: Option<Vec<u8>>,
    is_final: fn(&T) -> bool,
    finished: bool,
}

impl<S, T> Events<S, T> {
    fn read_line(&mut self, line: &[u8]) {
        // Event names repeat the type inside the data, and IDs and retry times serve reconnecting.
        let Some(value) = line.strip_prefix(b"data:") else { return };
        let value = value.strip_prefix(b" ").unwrap_or(value);
        match &mut self.data {
            Some(data) => {
                data.push(b'\n');
                data.extend_from_slice(value);
            }
            None => self.data = Some(value.to_vec()),
        }
    }
}

impl<S, T, B, E> Stream for Events<S, T>
where
    S: Stream<Item = std::result::Result<B, E>> + Unpin,
    B: AsRef<[u8]>,
    E: Display,
    T: DeserializeOwned,
{
    type Item = Result<T>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let this = &mut *self;
        while !this.finished {
            let line = ready!(this.lines.poll_line(cx)).transpose();
            let data = match line {
                Ok(Some(line)) if !line.bytes.is_empty() => {
                    this.read_line(&line.bytes);
                    continue;
                }
                Ok(Some(_)) => match this.data.take() {
                    Some(data) => data,
                    None => continue,
                },
                // The last event may lack its blank line. Anything else is a stream cut short.
                Ok(None) => {
                    let Some(data) = this.data.take() else {
                        this.finished = true;
                        return Poll::Ready(Some(Err(OllamaError::StreamError(
                            "Stream ended before the final event".to_string(),
                        ))));
                    };
                    data
                }
                Err(error) => {
                    this.finished = true;
                    return Poll::Ready(Some(Err(error)));
                }
            };
            if data == DONE {
                this.finished = true;
                break;
            }
            let event = parse_event(&data);
            this.finished = event.as_ref().map_or(true, this.is_final);
            return Poll::Ready(Some(event));
        }
        Poll::Ready(None)
    }
}

fn parse_event<T: DeserializeOwned>(data: &[u8]) -> Result<T> {
    if let Some(message) = error_message(data) {
        return Err(OllamaError::StreamError(message));
    }
    serde_json::from_slice(data).map_err(|error| {
        OllamaError::InvalidResponse(format!("Failed to parse stream event: {error}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::{StreamExt, stream};
    use serde_json::{Value, json};
    use std::convert::Infallible;

    async fn events(body: &str, chunk_size: usize) -> Vec<Result<Value>> {
        let chunks: Vec<_> = body
            .as_bytes()
            .chunks(chunk_size)
            .map(|chunk| Ok::<_, Infallible>(chunk.to_vec()))
            .collect();
        EventStream::new(stream::iter(chunks), |event: &Value| event["type"] == "stop")
            .collect()
            .await
    }

    #[tokio::test]
    async fn events_survive_any_chunking() {
        let body = concat!(
            ": keep-alive\r\n\r\n",
            "event: delta\r\ndata: {\"text\":\"Grüße\"}\r\n\r\n",
            "id: 7\ndata:{\"text\":\ndata: \"two lines\"}\n\n\n",
            "data: [DONE]\n\n",
            "data: {\"text\":\"after the end\"}\n\n",
        );
        for size in 1..=body.len() {
            let events: Vec<_> = events(body, size).await.into_iter().map(Result::unwrap).collect();
            assert_eq!(events, [json!({"text": "Grüße"}), json!({"text": "two lines"})], "{size}");
        }
    }

    #[tokio::test]
    async fn a_final_event_ends_the_stream_without_done() {
        let complete = events("data: {\"n\":1}\n\ndata: {\"type\":\"stop\"}", 9).await;
        assert_eq!(complete.len(), 2);
        assert!(complete.iter().all(Result::is_ok));
    }

    #[tokio::test]
    async fn a_missing_final_event_is_an_error() {
        let cut = events("data: {\"n\":1}\n\n", 64).await;
        assert_eq!(cut.len(), 2);
        assert!(matches!(cut[1], Err(OllamaError::StreamError(_))));
    }

    #[tokio::test]
    async fn error_events_end_the_stream_with_their_message() {
        for error in [
            r#"{"error":{"message":"runner crashed","type":"api_error","param":null,"code":null}}"#,
            r#"{"type":"error","error":{"type":"api_error","message":"runner crashed"}}"#,
            r#"{"error":"runner crashed"}"#,
        ] {
            let events =
                events(&format!("event: error\ndata: {error}\n\ndata: [DONE]\n\n"), 16).await;
            assert_eq!(events.len(), 1);
            assert!(matches!(
                &events[0],
                Err(OllamaError::StreamError(message)) if message == "runner crashed"
            ));
        }
    }
}
