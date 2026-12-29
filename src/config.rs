//! Configuration for the Ollama client

use crate::error::{OllamaError, Result};
use std::{fmt, time::Duration};
use url::Url;

/// Origin of Ollama's hosted API
pub const OLLAMA_CLOUD_URL: &str = "https://ollama.com";

/// Configuration for the Ollama client
///
/// Its `Debug` output names the headers but hides their values, which can be credentials.
#[derive(Clone)]
pub struct ClientConfig {
    /// Base URL for the Ollama API
    pub base_url: Url,
    /// Request timeout duration
    pub timeout: Duration,
    /// User agent string
    pub user_agent: String,
    /// Maximum number of retries for failed requests
    pub max_retries: u32,
    /// Delay between retries
    pub retry_delay: Duration,
    /// Whether to follow HTTP redirects
    pub follow_redirects: bool,
    /// Custom headers to include in requests
    pub headers: std::collections::HashMap<String, String>,
}

/// Lists header names and hides their values.
struct RedactedHeaders<'a>(&'a std::collections::HashMap<String, String>);

impl fmt::Debug for RedactedHeaders<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map().entries(self.0.keys().map(|name| (name, "<redacted>"))).finish()
    }
}

/// The URL without the password that its authority may hold.
fn redacted_url(url: &str) -> String {
    match Url::parse(url) {
        Ok(mut parsed) if parsed.password().is_some() => {
            // This fails only for URLs that can't hold a password.
            let _ = parsed.set_password(Some("redacted"));
            parsed.into()
        }
        _ => url.to_string(),
    }
}

impl fmt::Debug for ClientConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClientConfig")
            .field("base_url", &redacted_url(self.base_url.as_str()))
            .field("timeout", &self.timeout)
            .field("user_agent", &self.user_agent)
            .field("max_retries", &self.max_retries)
            .field("retry_delay", &self.retry_delay)
            .field("follow_redirects", &self.follow_redirects)
            .field("headers", &RedactedHeaders(&self.headers))
            .finish()
    }
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self {
            base_url: Url::parse("http://localhost:11434").expect("Default URL should be valid"),
            timeout: Duration::from_mins(2),
            user_agent: format!("ollama-rust-sdk/{}", env!("CARGO_PKG_VERSION")),
            max_retries: 3,
            retry_delay: Duration::from_secs(1),
            follow_redirects: true,
            headers: std::collections::HashMap::new(),
        }
    }
}

impl ClientConfig {
    /// Create a new client configuration with the specified base URL
    pub fn new<U: AsRef<str>>(base_url: U) -> Result<Self> {
        let base_url = Url::parse(base_url.as_ref())
            .map_err(|e| OllamaError::ConfigError(format!("Invalid base URL: {e}")))?;

        Ok(Self { base_url, ..Default::default() })
    }

    /// Create a builder for client configuration
    pub fn builder() -> ClientConfigBuilder {
        ClientConfigBuilder::new()
    }

    /// Get the full URL for an API endpoint
    pub fn endpoint_url(&self, path: &str) -> Result<Url> {
        let path = if path.starts_with('/') { path } else { &format!("/{path}") };

        self.base_url
            .join(path)
            .map_err(|e| OllamaError::ConfigError(format!("Invalid endpoint path '{path}': {e}")))
    }
}

/// Builder for client configuration
///
/// Its `Debug` output names the headers but hides their values, which can be credentials.
#[derive(Default)]
pub struct ClientConfigBuilder {
    base_url: Option<String>,
    timeout: Option<Duration>,
    user_agent: Option<String>,
    max_retries: Option<u32>,
    retry_delay: Option<Duration>,
    follow_redirects: Option<bool>,
    headers: std::collections::HashMap<String, String>,
}

impl fmt::Debug for ClientConfigBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClientConfigBuilder")
            .field("base_url", &self.base_url.as_deref().map(redacted_url))
            .field("timeout", &self.timeout)
            .field("user_agent", &self.user_agent)
            .field("max_retries", &self.max_retries)
            .field("retry_delay", &self.retry_delay)
            .field("follow_redirects", &self.follow_redirects)
            .field("headers", &RedactedHeaders(&self.headers))
            .finish()
    }
}

impl ClientConfigBuilder {
    /// Create a new configuration builder
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the base URL for the Ollama API
    pub fn base_url<U: Into<String>>(mut self, url: U) -> Self {
        self.base_url = Some(url.into());
        self
    }

    /// Set the request timeout
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// Set the user agent string
    pub fn user_agent<S: Into<String>>(mut self, user_agent: S) -> Self {
        self.user_agent = Some(user_agent.into());
        self
    }

    /// Set the maximum number of retries
    pub fn max_retries(mut self, retries: u32) -> Self {
        self.max_retries = Some(retries);
        self
    }

    /// Set the delay between retries
    pub fn retry_delay(mut self, delay: Duration) -> Self {
        self.retry_delay = Some(delay);
        self
    }

    /// Set whether to follow HTTP redirects
    pub fn follow_redirects(mut self, follow: bool) -> Self {
        self.follow_redirects = Some(follow);
        self
    }

    /// Add a custom header
    pub fn header<K: Into<String>, V: Into<String>>(mut self, key: K, value: V) -> Self {
        // Header names ignore case, so one that differs only in case is the same header.
        let key = key.into();
        self.headers.retain(|name, _| !name.eq_ignore_ascii_case(&key));
        self.headers.insert(key, value.into());
        self
    }

    /// Send an API key as a bearer token, as Ollama's hosted API expects
    ///
    /// The key goes to whatever server the base URL names, so use it only with an HTTPS URL that
    /// you trust.
    pub fn api_key<K: AsRef<str>>(self, api_key: K) -> Self {
        self.header("Authorization", format!("Bearer {}", api_key.as_ref().trim()))
    }

    /// Build the client configuration
    pub fn build(self) -> Result<ClientConfig> {
        let base_url = match self.base_url {
            Some(url) => Url::parse(&url)
                .map_err(|e| OllamaError::ConfigError(format!("Invalid base URL: {e}")))?,
            None => ClientConfig::default().base_url,
        };

        Ok(ClientConfig {
            base_url,
            timeout: self.timeout.unwrap_or_else(|| ClientConfig::default().timeout),
            user_agent: self.user_agent.unwrap_or_else(|| ClientConfig::default().user_agent),
            max_retries: self.max_retries.unwrap_or_else(|| ClientConfig::default().max_retries),
            retry_delay: self.retry_delay.unwrap_or_else(|| ClientConfig::default().retry_delay),
            follow_redirects: self
                .follow_redirects
                .unwrap_or_else(|| ClientConfig::default().follow_redirects),
            headers: self.headers,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = ClientConfig::default();
        assert_eq!(config.base_url.as_str(), "http://localhost:11434/");
        assert_eq!(config.timeout, Duration::from_mins(2));
        assert!(config.user_agent.contains("ollama-rust-sdk"));
    }

    #[test]
    fn test_config_builder() {
        let config = ClientConfig::builder()
            .base_url("http://example.com:8080")
            .timeout(Duration::from_mins(1))
            .max_retries(5)
            .header("X-Custom", "value")
            .build()
            .unwrap();

        assert_eq!(config.base_url.as_str(), "http://example.com:8080/");
        assert_eq!(config.timeout, Duration::from_mins(1));
        assert_eq!(config.max_retries, 5);
        assert_eq!(config.headers.get("X-Custom"), Some(&"value".to_string()));
    }

    #[test]
    fn a_header_replaces_one_whose_name_differs_in_case() {
        let config = ClientConfig::builder()
            .header("authorization", "Bearer old")
            .header("AUTHORIZATION", "Bearer older")
            .api_key("new")
            .build()
            .unwrap();
        assert_eq!(config.headers.len(), 1);
        assert_eq!(config.headers["Authorization"], "Bearer new");

        let config = ClientConfig::builder().api_key("old").header("authorization", "Bearer new");
        assert_eq!(config.build().unwrap().headers["authorization"], "Bearer new");
    }

    #[test]
    fn debug_output_hides_header_values() {
        let builder = ClientConfig::builder()
            .base_url("https://user:hidden@ollama.example.com")
            .api_key("sentinel-key")
            .header("X-Tenant", "hidden");
        let builder_debug = format!("{builder:?}");
        let config = builder.build().unwrap();
        assert_eq!(config.headers["Authorization"], "Bearer sentinel-key");
        let client = crate::OllamaClient::with_config(config.clone()).unwrap();

        for debug in [builder_debug, format!("{config:?}"), format!("{client:?}")] {
            // Leave the output out of the failure messages, because it may hold the key.
            assert!(debug.contains("Authorization") && debug.contains("X-Tenant"));
            assert!(!debug.contains("sentinel-key") && !debug.contains("hidden"));
        }
    }

    #[test]
    fn test_endpoint_url() {
        let config = ClientConfig::default();

        let url = config.endpoint_url("api/generate").unwrap();
        assert_eq!(url.as_str(), "http://localhost:11434/api/generate");

        let url = config.endpoint_url("/api/chat").unwrap();
        assert_eq!(url.as_str(), "http://localhost:11434/api/chat");
    }
}
