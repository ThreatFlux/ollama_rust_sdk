//! Server-sent events, the format of the OpenAI and Anthropic compatible streams

use super::{
    lines::{Lines, MAX_LINE_BYTES},
    ndjson::error_message,
};
use crate::error::{OllamaError, Result};
use futures_util::Stream;
use serde::de::DeserializeOwned;
use std::{
    fmt::Display,
    pin::Pin,
    task::{Context, Poll, ready},
};

/// Data of the marker that ends some streams.
const DONE: &[u8] = b"[DONE]";

/// Byte order mark that may start a stream.
const BOM: &[u8] = "\u{feff}".as_bytes();

/// How the stream of an endpoint ends when it is complete. Any other end is an error.
pub(crate) enum End<T> {
    /// With a `[DONE]` marker.
    Marker,
    /// With an event that matches.
    Event(fn(&T) -> bool),
}

/// Typed events of a compatible endpoint, as they arrive
///
/// The stream ends after its last event or its first error. A stream that the server closes before
/// the last event ends with an error. Dropping the stream closes the request.
pub struct EventStream<T> {
    inner: Pin<Box<dyn Stream<Item = Result<T>> + Send>>,
}

impl<T: DeserializeOwned + 'static> EventStream<T> {
    /// Decode a response body that ends as the endpoint defines.
    pub(crate) fn new<S, B, E>(body: S, end: End<T>) -> Self
    where
        S: Stream<Item = std::result::Result<B, E>> + Send + Unpin + 'static,
        B: AsRef<[u8]>,
        E: Display + 'static,
    {
        Self {
            inner: Box::pin(Events {
                lines: Lines::new(body),
                data: None,
                limit: MAX_LINE_BYTES,
                started: false,
                end,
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
    /// Most bytes that the data lines of one event may add up to.
    limit: usize,
    /// Whether the first line was read.
    started: bool,
    end: End<T>,
    finished: bool,
}

impl<S, T> Events<S, T> {
    fn read_line(&mut self, line: &[u8]) -> Result<()> {
        let line = if self.started { line } else { line.strip_prefix(BOM).unwrap_or(line) };
        self.started = true;
        // Event names repeat the type inside the data, and IDs and retry times serve reconnecting.
        let Some(value) = line.strip_prefix(b"data:") else { return Ok(()) };
        let value = value.strip_prefix(b" ").unwrap_or(value);
        let joined = self.data.as_ref().map_or(0, |data| data.len() + 1) + value.len();
        if joined > self.limit {
            return Err(OllamaError::StreamError(format!(
                "Stream event exceeds the {} byte limit",
                self.limit
            )));
        }
        match &mut self.data {
            Some(data) => {
                data.push(b'\n');
                data.extend_from_slice(value);
            }
            None => self.data = Some(value.to_vec()),
        }
        Ok(())
    }
}

impl<S, T, B, E> Stream for Events<S, T>
where
    S: Stream<Item = std::result::Result<B, E>> + Unpin,
    B: AsRef<[u8]>,
    E: Display + 'static,
    T: DeserializeOwned,
{
    type Item = Result<T>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let this = &mut *self;
        while !this.finished {
            let line = ready!(this.lines.poll_line(cx)).transpose();
            let data = match line {
                Ok(Some(line)) if !line.bytes.is_empty() => {
                    if let Err(error) = this.read_line(&line.bytes) {
                        this.finished = true;
                        return Poll::Ready(Some(Err(error)));
                    }
                    continue;
                }
                Ok(Some(_)) => {
                    this.started = true;
                    let Some(data) = this.data.take() else { continue };
                    data
                }
                // The last event may lack its blank line. Anything else is a stream cut short.
                Ok(None) => {
                    let Some(data) = this.data.take() else {
                        this.finished = true;
                        return Poll::Ready(Some(Err(cut_short())));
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
                return Poll::Ready(match this.end {
                    End::Marker => None,
                    End::Event(_) => Some(Err(cut_short())),
                });
            }
            let event = parse_event(&data);
            this.finished = match (&event, &this.end) {
                (Ok(event), End::Event(is_final)) => is_final(event),
                (Ok(_), End::Marker) => false,
                (Err(_), _) => true,
            };
            return Poll::Ready(Some(event));
        }
        Poll::Ready(None)
    }
}

fn cut_short() -> OllamaError {
    OllamaError::StreamError("Stream ended before the final event".to_string())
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

    const STOP: End<Value> = End::Event(|event| event["type"] == "stop");

    async fn events(body: &str, chunk_size: usize, end: End<Value>) -> Vec<Result<Value>> {
        let chunks: Vec<_> = body
            .as_bytes()
            .chunks(chunk_size)
            .map(|chunk| Ok::<_, Infallible>(chunk.to_vec()))
            .collect();
        EventStream::new(stream::iter(chunks), end).collect().await
    }

    #[tokio::test]
    async fn events_survive_any_chunking() {
        let body = concat!(
            "\u{feff}data: {\"text\":\"first\"}\n\n",
            ": keep-alive\r\n\r\n",
            "event: delta\r\ndata: {\"text\":\"Grüße\"}\r\n\r\n",
            "id: 7\ndata:{\"text\":\ndata: \"two lines\"}\n\n\n",
            "data: [DONE]\n\n",
            "data: {\"text\":\"after the end\"}\n\n",
        );
        for size in 1..=body.len() {
            let events: Vec<_> =
                events(body, size, End::Marker).await.into_iter().map(Result::unwrap).collect();
            assert_eq!(
                events,
                ["first", "Grüße", "two lines"].map(|text| json!({"text": text})),
                "{size}"
            );
        }
    }

    #[tokio::test]
    async fn a_byte_order_mark_is_skipped_on_the_first_line_only() {
        let body = "\n\u{feff}data: {\"n\":1}\n\ndata: {\"n\":2}\n\ndata: [DONE]\n\n";
        let events = events(body, 64, End::Marker).await;
        assert_eq!(events.into_iter().map(Result::unwrap).collect::<Vec<_>>(), [json!({"n": 2})]);
    }

    #[tokio::test]
    async fn a_final_event_ends_the_stream_without_a_marker() {
        let complete = events("data: {\"n\":1}\n\ndata: {\"type\":\"stop\"}", 9, STOP).await;
        assert_eq!(complete.len(), 2);
        assert!(complete.iter().all(Result::is_ok));
    }

    #[tokio::test]
    async fn any_other_end_is_one_error() {
        for (body, end) in [
            ("data: {\"n\":1}\n\n", STOP),
            ("data: {\"n\":1}\n\ndata: [DONE]\n\n", STOP),
            ("data: {\"n\":1}\n\n", End::Marker),
        ] {
            let cut = events(body, 64, end).await;
            assert_eq!(cut.len(), 2, "{body}");
            assert!(cut[0].is_ok());
            assert!(matches!(cut[1], Err(OllamaError::StreamError(_))));
        }
    }

    #[tokio::test]
    async fn the_lines_of_one_event_share_a_limit() {
        // Two lines of four bytes and the newline between them make nine.
        for (limit, fits) in [(9, true), (8, false)] {
            let body = b"data: [1,2\ndata: ,33]\n\ndata: [4]\n\n".to_vec();
            let events: Vec<Result<Value>> = Events {
                lines: Lines::new(stream::iter([Ok::<_, Infallible>(body)])),
                data: None,
                limit,
                started: false,
                end: End::Event(|event: &Value| *event == json!([4])),
                finished: false,
            }
            .collect()
            .await;
            if fits {
                assert_eq!(events[0].as_ref().unwrap(), &json!([1, 2, 33]));
                assert_eq!(events.len(), 2);
            } else {
                assert_eq!(events.len(), 1);
                assert!(matches!(
                    &events[0],
                    Err(OllamaError::StreamError(message)) if message.contains("8 byte limit")
                ));
            }
        }
    }

    #[tokio::test]
    async fn error_events_end_the_stream_with_their_message() {
        for error in [
            r#"{"error":{"message":"runner crashed","type":"api_error","param":null,"code":null}}"#,
            r#"{"type":"error","error":{"type":"api_error","message":"runner crashed"}}"#,
            r#"{"error":"runner crashed"}"#,
        ] {
            let events =
                events(&format!("event: error\ndata: {error}\n\ndata: [DONE]\n\n"), 16, STOP).await;
            assert_eq!(events.len(), 1);
            assert!(matches!(
                &events[0],
                Err(OllamaError::StreamError(message)) if message == "runner crashed"
            ));
        }
    }
}
