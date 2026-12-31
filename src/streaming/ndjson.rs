//! Newline-delimited JSON, the format of every native streaming endpoint

use super::lines::{Line, Lines};
use crate::error::{OllamaError, Result};
use futures_util::Stream;
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::Value;
use std::{
    fmt::Display,
    marker::PhantomData,
    pin::Pin,
    task::{Context, Poll, ready},
};

/// Typed records of a newline-delimited JSON body.
///
/// The stream ends after its first error, because nothing after a damaged record can be trusted.
pub(crate) struct NdjsonStream<S, T> {
    lines: Lines<S>,
    /// Recognizes the record that completes the stream.
    is_final: fn(&T) -> bool,
    /// Whether records may follow one that matches.
    may_continue: bool,
    /// Whether the latest record matched.
    complete: bool,
    finished: bool,
    record: PhantomData<fn() -> T>,
}

impl<S, T> NdjsonStream<S, T> {
    /// Decode records up to the first one that matches `is_final`, and report a body without one.
    ///
    /// Ollama can close a stream without an error object, so a missing final record is the only
    /// sign that the output was cut off.
    pub(crate) fn until(body: S, is_final: fn(&T) -> bool) -> Self {
        Self {
            lines: Lines::new(body),
            is_final,
            may_continue: false,
            complete: false,
            finished: false,
            record: PhantomData,
        }
    }

    /// Decode records until the body ends, and report a last one that doesn't match `is_final`.
    pub(crate) fn ending_with(body: S, is_final: fn(&T) -> bool) -> Self {
        Self { may_continue: true, ..Self::until(body, is_final) }
    }
}

impl<S, T, B, E> Stream for NdjsonStream<S, T>
where
    S: Stream<Item = std::result::Result<B, E>> + Unpin,
    B: AsRef<[u8]>,
    E: Display + 'static,
    T: DeserializeOwned,
{
    type Item = Result<T>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let this = &mut *self;
        if this.finished {
            return Poll::Ready(None);
        }
        loop {
            let item = match ready!(this.lines.poll_line(cx)) {
                Some(Ok(line)) if line.is_blank() => continue,
                Some(Ok(line)) => parse_record(&line),
                Some(Err(error)) => Err(error),
                None => {
                    this.finished = true;
                    return Poll::Ready((!this.complete).then(|| {
                        Err(OllamaError::StreamError(
                            "Stream ended before the final record".to_string(),
                        ))
                    }));
                }
            };
            this.complete = item.as_ref().is_ok_and(this.is_final);
            this.finished = item.is_err() || (this.complete && !this.may_continue);
            return Poll::Ready(Some(item));
        }
    }
}

fn parse_record<T: DeserializeOwned>(line: &Line) -> Result<T> {
    if let Some(message) = error_message(&line.bytes) {
        return Err(OllamaError::StreamError(message));
    }
    serde_json::from_slice(&line.bytes).map_err(|error| {
        if error.is_eof() && !line.terminated {
            OllamaError::StreamError("Stream ended in the middle of a record".to_string())
        } else {
            OllamaError::InvalidResponse(format!("Failed to parse stream record: {error}"))
        }
    })
}

/// The message of an error object that a stream reported under its original HTTP status.
///
/// Native endpoints send a string and the compatible ones an object with a `message`.
pub(super) fn error_message(record: &[u8]) -> Option<String> {
    #[derive(Deserialize)]
    struct ErrorRecord {
        error: Value,
    }

    match serde_json::from_slice::<ErrorRecord>(record).ok()?.error {
        Value::Null => None,
        Value::String(message) => Some(message),
        error => Some(match error.get("message").and_then(Value::as_str) {
            Some(message) => message.to_string(),
            None => error.to_string(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::{StreamExt, stream};
    use serde_json::json;
    use std::convert::Infallible;

    fn body<'a>(
        chunks: &'a [&'a [u8]],
    ) -> impl Stream<Item = std::result::Result<Vec<u8>, Infallible>> + Unpin + 'a {
        stream::iter(chunks.iter().map(|chunk| Ok(chunk.to_vec())))
    }

    async fn values(chunks: &[&[u8]]) -> Vec<Result<Value>> {
        // Any last record will do, so that these tests see only the framing.
        NdjsonStream::ending_with(body(chunks), |_| true).collect().await
    }

    #[tokio::test]
    async fn one_record_over_many_chunks_and_many_records_in_one() {
        let text = "{\"response\":\"Grüße 👋\"}\r\n\n{\"n\":2}\n{\"n\":3}".as_bytes();
        let expected = [json!({"response": "Grüße 👋"}), json!({"n": 2}), json!({"n": 3})];
        for size in 1..=text.len() {
            let chunks: Vec<_> = text.chunks(size).collect();
            let records: Vec<_> = values(&chunks).await.into_iter().map(Result::unwrap).collect();
            assert_eq!(records, expected, "chunks of {size} bytes");
        }
    }

    #[tokio::test]
    async fn an_error_object_ends_the_stream_with_its_message() {
        let records =
            values(&[b"{\"n\":1}\n{\"error\":\"model runner crashed\"}\n{\"n\":2}\n"]).await;
        assert_eq!(records.len(), 2);
        assert!(records[0].is_ok());
        assert!(matches!(
            &records[1],
            Err(OllamaError::StreamError(message)) if message == "model runner crashed"
        ));
    }

    #[tokio::test]
    async fn damaged_and_cut_records_are_reported_once() {
        let malformed = values(&[b"{\"n\":1}\nnot json\n{\"n\":2}\n"]).await;
        assert_eq!(malformed.len(), 2);
        assert!(matches!(malformed[1], Err(OllamaError::InvalidResponse(_))));

        let cut = values(&[b"{\"n\":1}\n{\"n\":"]).await;
        assert_eq!(cut.len(), 2);
        assert!(matches!(cut[1], Err(OllamaError::StreamError(_))));
    }

    #[tokio::test]
    async fn a_missing_final_record_is_an_error() {
        let is_final = |record: &Value| record["done"] == true;
        let complete: Vec<_> =
            NdjsonStream::until(body(&[b"{\"done\":false}\n{\"done\":true}"]), is_final)
                .collect()
                .await;
        assert_eq!(complete.len(), 2);
        assert!(complete.iter().all(Result::is_ok));

        let truncated: Vec<_> =
            NdjsonStream::until(body(&[b"{\"done\":false}\n"]), is_final).collect().await;
        assert_eq!(truncated.len(), 2);
        assert!(matches!(truncated[1], Err(OllamaError::StreamError(_))));
    }

    #[tokio::test]
    async fn only_the_last_record_completes_a_stream_that_may_continue() {
        let is_final = |record: &Value| record["status"] == "success";
        for (text, records, complete) in [
            (
                "{\"status\":\"success\"}\n{\"status\":\"writing\"}\n{\"status\":\"success\"}\n",
                3,
                true,
            ),
            ("{\"status\":\"success\"}\n{\"status\":\"writing\"}\n", 2, false),
            ("", 0, false),
        ] {
            let items: Vec<_> =
                NdjsonStream::ending_with(body(&[text.as_bytes()]), is_final).collect().await;
            assert_eq!(items.iter().filter(|item| item.is_ok()).count(), records, "{text}");
            assert_eq!(items.len(), records + usize::from(!complete), "{text}");
        }
    }

    #[test]
    fn error_messages_come_from_strings_and_objects() {
        assert_eq!(error_message(br#"{"error":"boom"}"#).as_deref(), Some("boom"));
        assert_eq!(
            error_message(br#"{"error":{"message":"boom","type":"api_error"}}"#).as_deref(),
            Some("boom")
        );
        assert_eq!(error_message(br#"{"error":null,"status":"success"}"#), None);
        assert_eq!(error_message(br#"{"status":"success"}"#), None);
    }
}
