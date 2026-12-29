//! Progress of model creation and publishing

use super::ndjson::{NdjsonStream, error_message};
use crate::{
    error::{OllamaError, Result},
    utils::http::expect_success,
};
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
    /// Human-readable status, which is `success` at the end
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
    /// Whether this update reports success
    ///
    /// Only the last update of a [`ProgressStream`] speaks for the whole operation. A layer whose `completed` equals its `total` is done, but the operation may not be.
    pub fn is_success(&self) -> bool {
        self.status == "success"
    }

    /// Read the reply of an operation without progress updates, which must report success.
    ///
    /// The server can send an error object or an unfinished status under HTTP 200.
    pub(crate) async fn read_final(response: reqwest::Response) -> Result<Self> {
        let response = expect_success(response).await?;
        let status = response.status().as_u16();
        let body = response.bytes().await?;
        if let Some(message) = error_message(&body) {
            return Err(OllamaError::ServerError { status, message });
        }
        let update: Self = serde_json::from_slice(&body)
            .map_err(|error| OllamaError::InvalidResponse(error.to_string()))?;
        if update.is_success() {
            return Ok(update);
        }
        Err(OllamaError::InvalidResponse(format!(
            "The server did not report success, its status is \"{}\"",
            update.status
        )))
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
/// The stream ends with an error unless the last update reports success. Follow it to its end, since
/// creating a model from one that the server has to pull first also reports the pull's success.
/// Dropping the stream closes the request, which cancels the operation on the server.
pub struct ProgressStream {
    inner: Pin<Box<dyn Stream<Item = Result<ProgressUpdate>> + Send>>,
}

impl ProgressStream {
    pub(crate) fn new(response: reqwest::Response) -> Self {
        let updates =
            NdjsonStream::ending_with(response.bytes_stream(), ProgressUpdate::is_success);
        Self { inner: Box::pin(updates) }
    }

    /// Wait for the operation to succeed
    ///
    /// # Errors
    /// Returns the first error of the stream.
    pub async fn wait(mut self) -> Result<()> {
        while let Some(update) = self.next().await {
            update?;
        }
        Ok(())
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
}
