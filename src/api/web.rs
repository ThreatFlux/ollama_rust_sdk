//! Hosted web search and fetch API implementation

use crate::{
    error::Result,
    models::web::{WebFetchRequest, WebFetchResponse, WebSearchRequest, WebSearchResponse},
    utils::http::{HttpClient, read_json},
};
use std::sync::Arc;

/// API implementation for Ollama's hosted web tools
pub struct WebApi;

impl WebApi {
    /// Search the web
    ///
    /// # Errors
    /// Returns an error if the HTTP request fails or the server returns an error.
    pub async fn search(
        http_client: &Arc<HttpClient>,
        request: WebSearchRequest,
    ) -> Result<WebSearchResponse> {
        read_json(http_client.post("api/web_search").json(&request).send().await?).await
    }

    /// Fetch a web page
    ///
    /// # Errors
    /// Returns an error if the HTTP request fails or the server returns an error.
    pub async fn fetch(http_client: &Arc<HttpClient>, url: &str) -> Result<WebFetchResponse> {
        let request = WebFetchRequest { url: url.to_string() };
        read_json(http_client.post("api/web_fetch").json(&request).send().await?).await
    }
}
