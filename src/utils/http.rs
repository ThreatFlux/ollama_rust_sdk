//! HTTP client utilities

use crate::{
    config::ClientConfig,
    error::{OllamaError, Result},
};
use reqwest::{
    Client, RequestBuilder, Response,
    header::{AUTHORIZATION, CONTENT_TYPE, COOKIE, HeaderName, HeaderValue, PROXY_AUTHORIZATION},
};
use serde::{Serialize, de::DeserializeOwned};

/// HTTP client wrapper for Ollama API requests
#[derive(Debug, Clone)]
pub struct HttpClient {
    client: Client,
    config: ClientConfig,
}

impl HttpClient {
    /// Create a new HTTP client with the given configuration
    pub fn new(config: ClientConfig) -> Result<Self> {
        let mut client_builder =
            Client::builder().timeout(config.timeout).user_agent(&config.user_agent);

        if config.follow_redirects {
            client_builder = client_builder.redirect(reqwest::redirect::Policy::limited(10));
        } else {
            client_builder = client_builder.redirect(reqwest::redirect::Policy::none());
        }

        let client = client_builder
            .build()
            .map_err(|e| OllamaError::ConfigError(format!("Failed to create HTTP client: {e}")))?;

        Ok(Self { client, config })
    }

    /// Make a GET request
    pub async fn get(&self, path: &str) -> Result<Response> {
        let url = self.config.endpoint_url(path)?;
        let request = self.client.get(url);
        self.send_request(request).await
    }

    /// Make a POST request
    pub fn post(&self, path: &str) -> PostRequestBuilder<'_> {
        let url = self.config.endpoint_url(path).expect("Valid URL");
        PostRequestBuilder { request: self.client.post(url), http_client: self }
    }

    /// Make a PUT request
    pub fn put(&self, path: &str) -> PutRequestBuilder<'_> {
        let url = self.config.endpoint_url(path).expect("Valid URL");
        PutRequestBuilder { request: self.client.put(url), http_client: self }
    }

    /// Make a DELETE request
    pub fn delete(&self, path: &str) -> DeleteRequestBuilder<'_> {
        let url = self.config.endpoint_url(path).expect("Valid URL");
        DeleteRequestBuilder { request: self.client.delete(url), http_client: self }
    }

    /// Make a HEAD request
    pub async fn head(&self, path: &str) -> Result<Response> {
        let url = self.config.endpoint_url(path)?;
        let request = self.client.head(url);
        self.send_request(request).await
    }

    /// Send a request with common headers and error handling
    ///
    /// Headers set on the request itself take precedence over configured headers, and each header
    /// is sent once. A body without an explicit content type is sent as JSON.
    async fn send_request(&self, request: RequestBuilder) -> Result<Response> {
        let mut request = request.build()?;
        let headers = request.headers_mut();

        for (key, value) in &self.config.headers {
            let (name, value) = parse_header(key, value)?;
            headers.entry(name).or_insert(value);
        }

        if request.body().is_some() {
            request
                .headers_mut()
                .entry(CONTENT_TYPE)
                .or_insert(HeaderValue::from_static("application/json"));
        }

        Ok(self.client.execute(request).await?)
    }
}

/// Turn a non-success status into a `ServerError` that holds the response body.
pub(crate) async fn expect_success(response: Response) -> Result<Response> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    Err(OllamaError::ServerError {
        status: status.as_u16(),
        message: response.text().await.unwrap_or_default(),
    })
}

/// Read a successful response as JSON.
pub(crate) async fn read_json<T: DeserializeOwned>(response: Response) -> Result<T> {
    decode_json(expect_success(response).await?).await
}

/// Read a body as JSON, whatever the status.
pub(crate) async fn decode_json<T: DeserializeOwned>(response: Response) -> Result<T> {
    let body = response.bytes().await?;
    serde_json::from_slice(&body).map_err(|e| OllamaError::InvalidResponse(e.to_string()))
}

/// Parse a configured header, naming the header but never its value when it is invalid.
fn parse_header(key: &str, value: &str) -> Result<(HeaderName, HeaderValue)> {
    let name = HeaderName::try_from(key)
        .map_err(|_| OllamaError::ConfigError(format!("Invalid header name '{key}'")))?;
    let mut value = HeaderValue::try_from(value)
        .map_err(|_| OllamaError::ConfigError(format!("Invalid value for header '{name}'")))?;
    value.set_sensitive(is_credential_header(&name));
    Ok((name, value))
}

/// Whether a header usually carries a credential and must stay out of diagnostics.
fn is_credential_header(name: &HeaderName) -> bool {
    [AUTHORIZATION, PROXY_AUTHORIZATION, COOKIE].contains(name) || name == "x-api-key"
}

/// Builder for POST requests
pub struct PostRequestBuilder<'a> {
    request: RequestBuilder,
    http_client: &'a HttpClient,
}

impl PostRequestBuilder<'_> {
    /// Set JSON body
    pub fn json<T: Serialize>(mut self, json: &T) -> Self {
        self.request = self.request.json(json);
        self
    }

    /// Set raw body
    pub fn body<T: Into<reqwest::Body>>(mut self, body: T) -> Self {
        self.request = self.request.body(body);
        self
    }

    /// Set a form body with files
    pub fn multipart(mut self, form: reqwest::multipart::Form) -> Self {
        self.request = self.request.multipart(form);
        self
    }

    /// Add a header
    pub fn header<K, V>(mut self, key: K, value: V) -> Self
    where
        K: AsRef<str>,
        V: AsRef<str>,
    {
        self.request = self.request.header(key.as_ref(), value.as_ref());
        self
    }

    /// Send the request
    pub async fn send(self) -> Result<Response> {
        self.http_client.send_request(self.request).await
    }
}

/// Builder for PUT requests
pub struct PutRequestBuilder<'a> {
    request: RequestBuilder,
    http_client: &'a HttpClient,
}

/// Builder for DELETE requests
pub struct DeleteRequestBuilder<'a> {
    request: RequestBuilder,
    http_client: &'a HttpClient,
}

impl PutRequestBuilder<'_> {
    /// Set raw body
    pub fn body<T: Into<reqwest::Body>>(mut self, body: T) -> Self {
        self.request = self.request.body(body);
        self
    }

    /// Add a header
    pub fn header<K, V>(mut self, key: K, value: V) -> Self
    where
        K: AsRef<str>,
        V: AsRef<str>,
    {
        self.request = self.request.header(key.as_ref(), value.as_ref());
        self
    }

    /// Send the request
    pub async fn send(self) -> Result<Response> {
        self.http_client.send_request(self.request).await
    }
}

impl DeleteRequestBuilder<'_> {
    /// Set JSON body
    pub fn json<T: Serialize>(mut self, json: &T) -> Self {
        self.request = self.request.json(json);
        self
    }

    /// Add a header
    pub fn header<K, V>(mut self, key: K, value: V) -> Self
    where
        K: AsRef<str>,
        V: AsRef<str>,
    {
        self.request = self.request.header(key.as_ref(), value.as_ref());
        self
    }

    /// Send the request
    pub async fn send(self) -> Result<Response> {
        self.http_client.send_request(self.request).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::{Mock, MockServer, ResponseTemplate, matchers::method};

    #[test]
    fn test_http_client_creation() {
        let config = ClientConfig::default();
        let client = HttpClient::new(config);
        assert!(client.is_ok());
    }

    #[tokio::test]
    async fn configured_and_request_headers_are_each_sent_once() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200))
            .expect(2)
            .mount(&server)
            .await;
        let config = ClientConfig::builder()
            .base_url(server.uri())
            .header("X-Tenant", "example")
            .header("content-type", "text/plain")
            .build()
            .unwrap();
        let client = HttpClient::new(config).unwrap();

        client.post("json").json(&serde_json::json!({"a": 1})).send().await.unwrap();
        client
            .post("binary")
            .header("Content-Type", "application/octet-stream")
            .body(vec![0xff_u8])
            .send()
            .await
            .unwrap();

        let requests = server.received_requests().await.unwrap();
        for (request, expected) in
            requests.iter().zip(["application/json", "application/octet-stream"])
        {
            let sent: Vec<_> = request.headers.get_all("content-type").iter().collect();
            assert_eq!(sent, [expected]);
            assert_eq!(request.headers["x-tenant"], "example");
        }
    }

    #[tokio::test]
    async fn invalid_configured_headers_are_reported_without_their_value() {
        let config = ClientConfig::builder().header("X-Secret", "to\nken").build().unwrap();
        let client = HttpClient::new(config).unwrap();

        let error = client.get("api/tags").await.unwrap_err().to_string();
        assert!(error.contains("x-secret"), "{error}");
        assert!(!error.contains("ken"), "{error}");
    }

    #[test]
    fn credential_headers_are_marked_sensitive() {
        for name in ["Authorization", "X-Api-Key", "Cookie", "Proxy-Authorization"] {
            assert!(parse_header(name, "secret").unwrap().1.is_sensitive(), "{name}");
        }
        assert!(!parse_header("X-Tenant", "example").unwrap().1.is_sensitive());
    }

    #[test]
    fn test_config_with_custom_headers() {
        let mut config = ClientConfig::default();
        config.headers.insert("X-Test".to_string(), "value".to_string());

        let client = HttpClient::new(config);
        assert!(client.is_ok());
    }
}
