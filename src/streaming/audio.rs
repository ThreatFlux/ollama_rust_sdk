//! Streamed audio data

use crate::error::{OllamaError, Result};
use futures_util::{Stream, StreamExt};
use std::{
    pin::Pin,
    task::{Context, Poll},
};

/// Generated audio, in pieces as the model speaks
///
/// Dropping the stream closes the request.
pub struct AudioStream {
    inner: Pin<Box<dyn Stream<Item = Result<Vec<u8>>> + Send>>,
}

impl AudioStream {
    pub(crate) fn new(response: reqwest::Response) -> Self {
        let pieces = response.bytes_stream().map(|piece| match piece {
            Ok(piece) => Ok(piece.to_vec()),
            Err(error) if error.is_timeout() => Err(OllamaError::Timeout),
            Err(error) => Err(OllamaError::NetworkError(error)),
        });
        Self { inner: Box::pin(pieces) }
    }
}

impl Stream for AudioStream {
    type Item = Result<Vec<u8>>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.inner.as_mut().poll_next(cx)
    }
}
