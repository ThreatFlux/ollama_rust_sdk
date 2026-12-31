//! Model creation request

use crate::models::chat::ChatMessage;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// Request to create a model from an existing model or from uploaded files
///
/// Set either [`from_model`](Self::from_model) or one or more [`file`](Self::file)s. The server
/// refuses a request without a source.
///
/// ```
/// use ollama_rust_sdk::CreateModelRequest;
///
/// let request = CreateModelRequest::new("mario")
///     .from_model("gemma4")
///     .system("You are Mario from Super Mario Bros.")
///     .parameter("temperature", 0.6);
/// assert_eq!(request.from.as_deref(), Some("gemma4"));
/// ```
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
pub struct CreateModelRequest {
    /// Name of the model to create
    pub model: String,

    /// Existing model to create from
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,

    /// Source file names and the digests of their uploaded blobs
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub files: BTreeMap<String, String>,

    /// Draft model file names and the digests of their uploaded blobs
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub draft_files: BTreeMap<String, String>,

    /// Prompt template
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template: Option<String>,

    /// Name of the renderer that builds prompts
    #[serde(skip_serializing_if = "Option::is_none")]
    pub renderer: Option<String>,

    /// Name of the parser that reads model output
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parser: Option<String>,

    /// License texts
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub license: Vec<String>,

    /// System prompt
    #[serde(skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,

    /// Default generation parameters, such as `temperature` or `num_ctx`
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub parameters: Map<String, Value>,

    /// Messages that start every conversation
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub messages: Vec<ChatMessage>,

    /// Quantization to apply while importing, such as `nvfp4`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quantize: Option<String>,

    /// Quantization to apply to the draft weights while importing
    #[serde(skip_serializing_if = "Option::is_none")]
    pub draft_quantize: Option<String>,

    /// Minimum Ollama version that the model needs
    #[serde(skip_serializing_if = "Option::is_none")]
    pub requires: Option<String>,

    /// Capabilities to add to the inherited or inferred ones
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub capabilities: Vec<String>,

    /// Whether to stream progress; set by the client method that sends the request
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream: Option<bool>,
}

impl CreateModelRequest {
    /// Start a request for a new model name
    pub fn new<S: Into<String>>(model: S) -> Self {
        Self { model: model.into(), ..Self::default() }
    }

    /// Create from an existing model
    pub fn from_model<S: Into<String>>(mut self, model: S) -> Self {
        self.from = Some(model.into());
        self
    }

    /// Create from a file whose blob was uploaded with `OllamaClient::create_blob`
    pub fn file<N: Into<String>, D: Into<String>>(mut self, name: N, digest: D) -> Self {
        self.files.insert(name.into(), digest.into());
        self
    }

    /// Add an uploaded draft model file
    pub fn draft_file<N: Into<String>, D: Into<String>>(mut self, name: N, digest: D) -> Self {
        self.draft_files.insert(name.into(), digest.into());
        self
    }

    /// Set the prompt template
    pub fn template<S: Into<String>>(mut self, template: S) -> Self {
        self.template = Some(template.into());
        self
    }

    /// Set the renderer
    pub fn renderer<S: Into<String>>(mut self, renderer: S) -> Self {
        self.renderer = Some(renderer.into());
        self
    }

    /// Set the parser
    pub fn parser<S: Into<String>>(mut self, parser: S) -> Self {
        self.parser = Some(parser.into());
        self
    }

    /// Add a license text
    pub fn license<S: Into<String>>(mut self, license: S) -> Self {
        self.license.push(license.into());
        self
    }

    /// Set the system prompt
    pub fn system<S: Into<String>>(mut self, system: S) -> Self {
        self.system = Some(system.into());
        self
    }

    /// Set a default generation parameter
    pub fn parameter<K: Into<String>, V: Into<Value>>(mut self, key: K, value: V) -> Self {
        self.parameters.insert(key.into(), value.into());
        self
    }

    /// Add a message that starts every conversation
    pub fn message(mut self, message: ChatMessage) -> Self {
        self.messages.push(message);
        self
    }

    /// Set the quantization to apply while importing
    pub fn quantize<S: Into<String>>(mut self, quantize: S) -> Self {
        self.quantize = Some(quantize.into());
        self
    }

    /// Set the quantization to apply to the draft weights
    pub fn draft_quantize<S: Into<String>>(mut self, quantize: S) -> Self {
        self.draft_quantize = Some(quantize.into());
        self
    }

    /// Set the minimum Ollama version
    pub fn requires<S: Into<String>>(mut self, version: S) -> Self {
        self.requires = Some(version.into());
        self
    }

    /// Add a capability
    pub fn capability<S: Into<String>>(mut self, capability: S) -> Self {
        self.capabilities.push(capability.into());
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_minimal_request_sends_only_what_was_set() {
        let request = CreateModelRequest::new("mario").from_model("gemma4");
        assert_eq!(
            serde_json::to_value(request).unwrap(),
            json!({"model": "mario", "from": "gemma4"})
        );
    }

    #[test]
    fn every_documented_field_has_its_wire_name() {
        let request = CreateModelRequest::new("custom")
            .file("model-00001-of-00002.gguf", "sha256:aa")
            .file("model-00002-of-00002.gguf", "sha256:bb")
            .draft_file("draft.safetensors", "sha256:cc")
            .template("{{ .Prompt }}")
            .renderer("gemma4")
            .parser("gemma4")
            .license("MIT")
            .license("Apache-2.0")
            .system("Be brief.")
            .parameter("num_ctx", 8192)
            .parameter("stop", vec!["<end>"])
            .message(ChatMessage::user("Hi"))
            .quantize("nvfp4")
            .draft_quantize("q8_0")
            .requires("0.40.0")
            .capability("decision");
        assert_eq!(
            serde_json::to_value(request).unwrap(),
            json!({
                "model": "custom",
                "files": {
                    "model-00001-of-00002.gguf": "sha256:aa",
                    "model-00002-of-00002.gguf": "sha256:bb"
                },
                "draft_files": {"draft.safetensors": "sha256:cc"},
                "template": "{{ .Prompt }}",
                "renderer": "gemma4",
                "parser": "gemma4",
                "license": ["MIT", "Apache-2.0"],
                "system": "Be brief.",
                "parameters": {"num_ctx": 8192, "stop": ["<end>"]},
                "messages": [{"role": "user", "content": "Hi"}],
                "quantize": "nvfp4",
                "draft_quantize": "q8_0",
                "requires": "0.40.0",
                "capabilities": ["decision"]
            })
        );
    }
}
