//! System One decision API implementation

use crate::{
    error::Result,
    models::system_one::{SystemOneRequest, SystemOneResponse},
    utils::http::{HttpClient, read_json},
};
use std::sync::Arc;

/// API implementation for decision models
pub struct SystemOneApi;

impl SystemOneApi {
    /// Answer questions about a state
    ///
    /// # Errors
    /// Returns an error if the HTTP request fails or the server returns an error.
    pub async fn ask(
        http_client: &Arc<HttpClient>,
        request: &SystemOneRequest,
    ) -> Result<SystemOneResponse> {
        read_json(http_client.post("v1/systemone").json(request).send().await?).await
    }
}
