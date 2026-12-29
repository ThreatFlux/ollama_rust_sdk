//! Hosted web search and fetch models

use crate::models::openai::null_as_default;
use serde::{Deserialize, Serialize};

/// Request for a web search
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct WebSearchRequest {
    /// What to search for
    pub query: String,

    /// Most results to return, up to 10; the server's default is 3
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_results: Option<u32>,
}

impl WebSearchRequest {
    /// Search for a query
    pub fn new<S: Into<String>>(query: S) -> Self {
        Self { query: query.into(), max_results: None }
    }

    /// Set the most results to return, up to 10
    pub fn max_results(mut self, max_results: u32) -> Self {
        self.max_results = Some(max_results);
        self
    }
}

impl<S: Into<String>> From<S> for WebSearchRequest {
    fn from(query: S) -> Self {
        Self::new(query)
    }
}

/// Results of a web search
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct WebSearchResponse {
    /// Matching pages
    #[serde(deserialize_with = "null_as_default")]
    pub results: Vec<WebSearchResult>,
}

/// A page that matches a web search
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct WebSearchResult {
    /// Title of the page
    pub title: String,

    /// Address of the page
    pub url: String,

    /// Relevant part of the page
    pub content: String,
}

/// Request to fetch a web page
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct WebFetchRequest {
    /// Address of the page
    pub url: String,
}

/// A fetched web page
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct WebFetchResponse {
    /// Title of the page
    pub title: String,

    /// Main content of the page
    pub content: String,

    /// Links found on the page
    #[serde(default, deserialize_with = "null_as_default")]
    pub links: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::openai::CompatibleModelList;

    #[test]
    fn lists_may_be_null_but_not_missing() {
        let nothing = serde_json::from_str::<WebSearchResponse>(r#"{"results":null}"#).unwrap();
        assert_eq!(nothing.results, []);
        let page = r#"{"title":"Ollama","content":"Text","links":null}"#;
        assert_eq!(serde_json::from_str::<WebFetchResponse>(page).unwrap().links, [""; 0]);
        let models = r#"{"object":"list","data":null}"#;
        assert_eq!(serde_json::from_str::<CompatibleModelList>(models).unwrap().data, []);

        assert!(serde_json::from_str::<WebSearchResponse>(r#"{"error":"failed"}"#).is_err());
        assert!(serde_json::from_str::<CompatibleModelList>(r#"{"error":"failed"}"#).is_err());
    }
}
