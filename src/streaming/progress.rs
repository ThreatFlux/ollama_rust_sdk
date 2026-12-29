//! Progress of model creation and publishing

use crate::error::{OllamaError, Result};
use futures_util::{Stream, StreamExt};
use serde::{Deserialize, Serialize};
use std::{
    pin::Pin,
    task::{Context, Poll},
};

/// One status update of a model operation
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ProgressUpdate {
    /// Human-readable status, which is `success` when the whole operation is done
    #[serde(default)]
    pub status: String,

    /// Digest of the layer that this update is about
    #[serde(skip_serializing_if = "Option::is_none")]
    pub digest: Option<String>,

    /// Size of the layer in bytes
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<u64>,

    /// Bytes of the layer transferred so far
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completed: Option<u64>,
}

impl ProgressUpdate {
    /// Whether the whole operation succeeded
    ///
    /// A layer whose `completed` equals its `total` is done, but the operation may not be.
    pub fn is_success(&self) -> bool {
        self.status == "success"
    }

    /// How much of the current layer was transferred, from 0.0 to 100.0
    pub fn percentage(&self) -> Option<f64> {
        match (self.completed, self.total) {
            (completed, Some(total)) if total > 0 => {
                Some(completed.unwrap_or(0) as f64 / total as f64 * 100.0)
            }
            _ => None,
        }
    }
}

/// Status updates of a model operation, as they arrive
///
/// Dropping the stream closes the request, which cancels the operation on the server.
pub struct ProgressStream {
    inner: Pin<Box<dyn Stream<Item = Result<ProgressUpdate>> + Send>>,
}

impl ProgressStream {
    pub(crate) fn new(stream: impl Stream<Item = Result<ProgressUpdate>> + Send + 'static) -> Self {
        Self { inner: Box::pin(stream) }
    }

    /// Wait for the operation to succeed
    ///
    /// # Errors
    /// Returns the first error of the stream, or a `StreamError` if it ends without a `success`
    /// status.
    pub async fn wait(mut self) -> Result<()> {
        while let Some(update) = self.next().await {
            if update?.is_success() {
                return Ok(());
            }
        }
        Err(OllamaError::StreamError("Stream ended before the operation succeeded".to_string()))
    }
}

impl Stream for ProgressStream {
    type Item = Result<ProgressUpdate>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.inner.as_mut().poll_next(cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::stream;

    fn update(json: &str) -> ProgressUpdate {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn a_finished_layer_is_not_a_finished_operation() {
        let layer = update(r#"{"status":"pushing","digest":"sha256:aa","total":8,"completed":8}"#);
        assert_eq!(layer.percentage(), Some(100.0));
        assert!(!layer.is_success());

        assert_eq!(update(r#"{"status":"pushing","total":8}"#).percentage(), Some(0.0));
        assert_eq!(update(r#"{"status":"success"}"#).percentage(), None);
        assert!(update(r#"{"status":"success"}"#).is_success());
    }

    #[tokio::test]
    async fn waiting_needs_the_success_status() {
        let parsing = || Ok(update(r#"{"status":"parsing GGUF"}"#));
        let success = || Ok(update(r#"{"status":"success"}"#));

        assert!(ProgressStream::new(stream::iter([parsing(), success()])).wait().await.is_ok());
        assert!(matches!(
            ProgressStream::new(stream::iter([parsing()])).wait().await,
            Err(OllamaError::StreamError(_))
        ));
    }
}
