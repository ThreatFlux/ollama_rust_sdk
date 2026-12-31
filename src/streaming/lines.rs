//! Line framing shared by the newline-delimited JSON and server-sent event decoders

use crate::error::{OllamaError, Result};
use futures_util::Stream;
use std::{
    any::Any,
    fmt::Display,
    pin::Pin,
    task::{Context, Poll, ready},
};

/// Longest line accepted from a stream. This is the limit of Ollama's own client.
///
/// It also limits an event whose data spans several lines.
pub(super) const MAX_LINE_BYTES: usize = 8 * 1024 * 1024;

/// One line of a response body, without its line ending.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Line {
    pub(super) bytes: Vec<u8>,
    /// Whether a newline ended the line, as opposed to the end of the body.
    pub(super) terminated: bool,
}

impl Line {
    pub(super) fn is_blank(&self) -> bool {
        self.bytes.iter().all(u8::is_ascii_whitespace)
    }
}

/// Splits a response body into lines, however the network divided it into chunks.
///
/// Lines stay bytes until they are complete, so a chunk may end inside a UTF-8 character.
pub(super) struct Lines<S> {
    body: S,
    buffer: Vec<u8>,
    /// Bytes at the front of `buffer` that were already returned.
    consumed: usize,
    /// Bytes at the front of `buffer` that hold no newline after `consumed`.
    scanned: usize,
    limit: usize,
    body_ended: bool,
}

impl<S> Lines<S> {
    pub(super) fn new(body: S) -> Self {
        Self {
            body,
            buffer: Vec::new(),
            consumed: 0,
            scanned: 0,
            limit: MAX_LINE_BYTES,
            body_ended: false,
        }
    }

    fn push(&mut self, chunk: &[u8]) {
        self.buffer.drain(..self.consumed);
        self.scanned -= self.consumed;
        self.consumed = 0;
        self.buffer.extend_from_slice(chunk);
    }

    fn take_line(&mut self) -> Result<Option<Line>> {
        let newline = self.buffer[self.scanned..].iter().position(|byte| *byte == b'\n');
        let end = newline.map_or(self.buffer.len(), |offset| self.scanned + offset);
        if end - self.consumed > self.limit {
            return Err(OllamaError::StreamError(format!(
                "Stream line exceeds the {} byte limit",
                self.limit
            )));
        }
        if newline.is_none() && (!self.body_ended || end == self.consumed) {
            self.scanned = end;
            return Ok(None);
        }

        let line = &self.buffer[self.consumed..end];
        let bytes = line.strip_suffix(b"\r").unwrap_or(line).to_vec();
        self.consumed = (end + 1).min(self.buffer.len());
        self.scanned = self.consumed;
        Ok(Some(Line { bytes, terminated: newline.is_some() }))
    }
}

impl<S, B, E> Lines<S>
where
    S: Stream<Item = std::result::Result<B, E>> + Unpin,
    B: AsRef<[u8]>,
    E: Display + 'static,
{
    pub(super) fn poll_line(&mut self, cx: &mut Context<'_>) -> Poll<Option<Result<Line>>> {
        loop {
            if let Some(line) = self.take_line().transpose() {
                return Poll::Ready(Some(line));
            }
            if self.body_ended {
                return Poll::Ready(None);
            }
            match ready!(Pin::new(&mut self.body).poll_next(cx)) {
                Some(Ok(chunk)) => self.push(chunk.as_ref()),
                Some(Err(error)) => {
                    return Poll::Ready(Some(Err(body_error(&error))));
                }
                None => self.body_ended = true,
            }
        }
    }
}

/// Report a body that broke off, and a passed deadline as such.
fn body_error<E: Display + 'static>(error: &E) -> OllamaError {
    match (error as &dyn Any).downcast_ref::<reqwest::Error>() {
        Some(error) if error.is_timeout() => OllamaError::Timeout,
        _ => OllamaError::StreamError(error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::stream;
    use std::{convert::Infallible, future::poll_fn};

    async fn lines(chunks: &[&[u8]], limit: usize) -> Vec<Result<Line>> {
        let body = stream::iter(chunks.iter().map(|chunk| Ok::<_, Infallible>(chunk.to_vec())));
        let mut lines = Lines { limit, ..Lines::new(body) };
        let mut collected = Vec::new();
        while let Some(line) = poll_fn(|cx| lines.poll_line(cx)).await {
            let failed = line.is_err();
            collected.push(line);
            if failed {
                break;
            }
        }
        collected
    }

    fn line(text: &str, terminated: bool) -> Line {
        Line { bytes: text.as_bytes().to_vec(), terminated }
    }

    #[tokio::test]
    async fn every_split_of_a_body_gives_the_same_lines() {
        let body = "one\r\n\ntwo é\nlast".as_bytes();
        for split in 0..=body.len() {
            for second in split..=body.len() {
                let chunks = [&body[..split], &body[split..second], &body[second..]];
                let collected: Vec<_> =
                    lines(&chunks, 64).await.into_iter().map(Result::unwrap).collect();
                assert_eq!(
                    collected,
                    [line("one", true), line("", true), line("two é", true), line("last", false)],
                    "split at {split} and {second}"
                );
            }
        }
    }

    #[tokio::test]
    async fn a_line_over_the_limit_is_an_error_whether_or_not_it_ends() {
        for chunks in [&[b"12345".as_slice()][..], &[b"123".as_slice(), b"45\n"][..]] {
            let collected = lines(chunks, 4).await;
            assert_eq!(collected.len(), 1);
            assert!(matches!(collected[0], Err(OllamaError::StreamError(_))));
        }
        assert_eq!(lines(&[b"1234\n12", b"34\n"], 4).await.len(), 2);
    }
}
