//! Model information and management structures

use crate::models::common::Think;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// Information about a single model
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Model {
    /// Model name
    pub name: String,

    /// Model size in bytes
    pub size: u64,

    /// Digest/hash of the model
    pub digest: String,

    /// When the model was last modified
    #[serde(default)]
    pub modified_at: Option<Timestamp>,

    /// Model details
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<ModelDetails>,

    /// What the model can do, such as `completion`, `vision` or `tools`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capabilities: Option<Vec<String>>,

    /// Name of the upstream model, for a model that runs in the cloud
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remote_model: Option<String>,

    /// URL of the upstream host, for a model that runs in the cloud
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remote_host: Option<String>,
}

/// List of models response
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModelList {
    /// Available models
    pub models: Vec<Model>,
}

/// Detailed model information
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModelInfo {
    /// License information
    #[serde(skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,

    /// Modelfile content
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modelfile: Option<String>,

    /// Model parameters
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parameters: Option<String>,

    /// Template used by the model
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template: Option<String>,

    /// System message/prompt
    #[serde(skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,

    /// Model details
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<ModelDetails>,

    /// Model messages (conversation examples)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub messages: Option<Vec<crate::models::chat::ChatMessage>>,

    /// What the model can do, such as `completion`, `vision`, `tools` or `thinking`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capabilities: Option<Vec<String>>,

    /// Values that requests can send in `think`, which are unknown when this is unset
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thinking: Option<ThinkingControls>,

    /// Metadata of the model file, keyed as `<architecture>.context_length` and the like
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model_info: Option<Map<String, Value>>,

    /// License texts, one per license layer
    #[serde(skip_serializing_if = "Option::is_none")]
    pub licenses: Option<Vec<String>>,

    /// When the model was last modified
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modified_at: Option<Timestamp>,

    /// Name of the renderer that builds prompts
    #[serde(skip_serializing_if = "Option::is_none")]
    pub renderer: Option<String>,

    /// Name of the parser that reads model output
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parser: Option<String>,

    /// Where the chat prompt comes from, such as `renderer`, `go_template` or `none`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template_source: Option<String>,

    /// Voices of a speech model
    #[serde(skip_serializing_if = "Option::is_none")]
    pub voices: Option<Vec<String>>,
}

impl ModelInfo {
    /// Whether the server lists a capability, such as `vision`, for this model
    pub fn has_capability(&self, capability: &str) -> bool {
        self.capabilities.iter().flatten().any(|listed| listed == capability)
    }

    /// Longest context the model was built for, in tokens
    ///
    /// The server may run the model with a shorter one, which [`RunningModel`] reports.
    pub fn context_length(&self) -> Option<u64> {
        let model_info = self.model_info.as_ref()?;
        let architecture = model_info.get("general.architecture")?.as_str()?;
        model_info.get(&format!("{architecture}.context_length"))?.as_u64()
    }
}

/// Thinking controls that a model supports
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ThinkingControls {
    /// Supported values; only `false` means that the model doesn't think
    pub values: Vec<Think>,

    /// Value that applies when a request sets none
    #[serde(default)]
    pub default: Option<Think>,
}

/// Detailed technical information about a model
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelDetails {
    /// Model family (e.g., "qwen", "llama")
    pub family: String,

    /// Model format (e.g., "gguf")
    pub format: String,

    /// Parameter size (e.g., "30B")
    pub parameter_size: String,

    /// Quantization level (e.g., "Q4_K_M")
    pub quantization_level: String,

    /// Families this model belongs to
    #[serde(skip_serializing_if = "Option::is_none")]
    pub families: Option<Vec<String>>,

    /// Parent model if this is a variant
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_model: Option<String>,
}

/// Information about a running model
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RunningModel {
    /// Model name
    pub name: String,

    /// Model size in bytes
    pub size: u64,

    /// Digest/hash of the model
    pub digest: String,

    /// Model details
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<ModelDetails>,

    /// When the model expires from memory
    #[serde(default)]
    pub expires_at: Option<Timestamp>,

    /// Size in memory
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_vram: Option<u64>,

    /// Context length that the model was loaded with, in tokens
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context_length: Option<u64>,
}

/// List of running models
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RunningModels {
    /// Currently running models
    pub models: Vec<RunningModel>,
}

/// Model pull progress information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PullProgress {
    /// Status of the pull operation
    pub status: String,

    /// Current digest being processed
    #[serde(skip_serializing_if = "Option::is_none")]
    pub digest: Option<String>,

    /// Total bytes to download
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<u64>,

    /// Bytes completed
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completed: Option<u64>,
}

impl PullProgress {
    /// Calculate progress percentage (0.0 to 100.0)
    pub fn percentage(&self) -> Option<f64> {
        match (self.completed, self.total) {
            (Some(completed), Some(total)) if total > 0 => {
                Some((completed as f64 / total as f64) * 100.0)
            }
            _ => None,
        }
    }

    /// Check if the whole pull is complete, which only its last update reports
    ///
    /// An update whose `completed` equals its `total` ends one layer, not the pull.
    pub fn is_complete(&self) -> bool {
        self.status == "success"
    }
}

/// Model creation progress
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateProgress {
    /// Status of the creation
    pub status: String,

    /// Progress details
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// Model copy request
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CopyRequest {
    /// Source model name
    pub source: String,

    /// Destination model name
    pub destination: String,
}

/// Model delete request
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeleteRequest {
    /// Model name to delete
    #[serde(rename = "model", alias = "name")]
    pub name: String,
}

/// Model show request
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShowRequest {
    /// Model name to show
    #[serde(rename = "model", alias = "name")]
    pub name: String,

    /// Include verbose information
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verbose: Option<bool>,
}

/// Model pull request
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PullRequest {
    /// Model name to pull
    #[serde(rename = "model", alias = "name")]
    pub name: String,

    /// Whether to stream progress updates
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream: Option<bool>,

    /// Insecure mode (skip TLS verification)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub insecure: Option<bool>,
}

/// Model push request
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[non_exhaustive]
pub struct PushRequest {
    /// Model to publish, named `<namespace>/<model>:<tag>`
    pub model: String,

    /// Whether to allow an insecure connection to the registry
    #[serde(skip_serializing_if = "Option::is_none")]
    pub insecure: Option<bool>,

    /// Whether to stream progress; set by the client method that sends the request
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream: Option<bool>,
}

impl PushRequest {
    /// Publish a model
    pub fn new<S: Into<String>>(model: S) -> Self {
        Self { model: model.into(), ..Self::default() }
    }

    /// Set whether to allow an insecure connection to the registry
    pub fn insecure(mut self, insecure: bool) -> Self {
        self.insecure = Some(insecure);
        self
    }
}

impl<S: Into<String>> From<S> for PushRequest {
    fn from(model: S) -> Self {
        Self::new(model)
    }
}

/// Model create request with a Modelfile, which current servers refuse
#[deprecated(
    since = "0.3.0",
    note = "Ollama no longer accepts a Modelfile; use `models::create::CreateModelRequest`"
)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateRequest {
    /// Name for the new model
    pub name: String,

    /// Modelfile content
    pub modelfile: String,

    /// Whether to stream progress updates
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream: Option<bool>,

    /// Quantization method
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quantize: Option<String>,
}

impl Model {
    /// Get a human-readable size string
    pub fn size_string(&self) -> String {
        format_bytes(self.size)
    }

    /// Check if this model is a fine-tune or custom model
    pub fn is_custom(&self) -> bool {
        self.name.contains(':') && !self.name.contains("latest")
    }

    /// Get the base model name (without tags)
    pub fn base_name(&self) -> &str {
        self.name.split(':').next().unwrap_or(&self.name)
    }

    /// Get the model tag (part after ':')
    pub fn tag(&self) -> Option<&str> {
        self.name.split(':').nth(1)
    }
}

impl RunningModel {
    /// Get a human-readable size string
    pub fn size_string(&self) -> String {
        format_bytes(self.size)
    }

    /// Get VRAM usage as a string
    pub fn vram_string(&self) -> String {
        self.size_vram.map_or_else(|| "Unknown".to_string(), format_bytes)
    }

    /// Check if the model is about to expire soon (within 1 minute)
    pub fn expires_soon(&self) -> bool {
        match self.expires_at {
            Some(expires_at) => {
                let now = Timestamp::now();
                let time_until_expiry = expires_at - now;
                time_until_expiry.as_secs() / 60 <= 1
            }
            None => false,
        }
    }
}

/// Helper function to format bytes in human-readable format
fn format_bytes(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB"];
    const THRESHOLD: u64 = 1024;

    if bytes == 0 {
        return "0 B".to_string();
    }

    let mut size = bytes as f64;
    let mut unit_index = 0;

    while size >= THRESHOLD as f64 && unit_index < UNITS.len() - 1 {
        size /= THRESHOLD as f64;
        unit_index += 1;
    }

    if unit_index == 0 {
        format!("{} {}", size as u64, UNITS[unit_index])
    } else {
        format!("{:.1} {}", size, UNITS[unit_index])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_bytes() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1024), "1.0 KB");
        assert_eq!(format_bytes(1536), "1.5 KB");
        assert_eq!(format_bytes(1048576), "1.0 MB");
        assert_eq!(format_bytes(1073741824), "1.0 GB");
    }

    #[test]
    fn test_model_methods() {
        let model = Model {
            name: "qwen3:30b-a3b".to_string(),
            size: 1073741824, // 1GB
            digest: "sha256:abc123".to_string(),
            modified_at: None,
            details: None,
            ..Default::default()
        };

        assert_eq!(model.base_name(), "qwen3");
        assert_eq!(model.tag(), Some("30b-a3b"));
        assert!(model.is_custom());
        assert_eq!(model.size_string(), "1.0 GB");
    }

    #[test]
    fn test_pull_progress() {
        let progress = PullProgress {
            status: "downloading".to_string(),
            digest: Some("sha256:abc".to_string()),
            total: Some(1000),
            completed: Some(500),
        };

        assert_eq!(progress.percentage(), Some(50.0));
        assert!(!progress.is_complete());
        assert!(!PullProgress { completed: Some(1000), ..progress }.is_complete());

        let complete_progress = PullProgress {
            status: "success".to_string(),
            digest: None,
            total: None,
            completed: None,
        };

        assert!(complete_progress.is_complete());
    }

    #[test]
    fn show_replies_keep_capabilities_thinking_and_context_length() {
        // Shortened from the example in Ollama's OpenAPI document.
        let info: ModelInfo = serde_json::from_value(serde_json::json!({
            "parameters": "temperature 0.7\nnum_ctx 2048",
            "license": "Gemma Terms of Use",
            "licenses": ["Gemma Terms of Use"],
            "capabilities": ["completion", "thinking", "vision"],
            "thinking": {"values": [false, "low", "high"], "default": "low"},
            "modified_at": "2025-08-14T15:49:43.634137516-07:00",
            "details": {
                "parent_model": "",
                "format": "gguf",
                "family": "gemma4",
                "families": ["gemma4"],
                "parameter_size": "8.0B",
                "quantization_level": "Q4_K_M"
            },
            "model_info": {
                "gemma4.context_length": 131_072,
                "gemma4.vision.block_count": 16,
                "general.architecture": "gemma4",
                "tokenizer.ggml.merges": null
            }
        }))
        .unwrap();

        assert!(info.has_capability("vision"));
        assert!(!info.has_capability("tools"));
        assert_eq!(info.context_length(), Some(131_072));
        let thinking = info.thinking.unwrap();
        assert_eq!(thinking.values, [Think::from(false), Think::from("low"), Think::from("high")]);
        assert_eq!(thinking.default, Some(Think::from("low")));
        assert_eq!(info.modified_at.unwrap().to_string(), "2025-08-14T22:49:43.634137516Z");
    }

    #[test]
    fn show_replies_without_metadata_have_no_context_length() {
        let info = ModelInfo::default();
        assert_eq!(info.context_length(), None);
        assert!(!info.has_capability("completion"));

        let info: ModelInfo =
            serde_json::from_str(r#"{"model_info":{"general.architecture":"llama"}}"#).unwrap();
        assert_eq!(info.context_length(), None);
    }

    #[test]
    fn model_requests_send_the_documented_field_name() {
        let expected = serde_json::json!({"model": "gemma4"});
        let name = "gemma4".to_string();
        let show = ShowRequest { name: name.clone(), verbose: None };
        let delete = DeleteRequest { name: name.clone() };
        let pull = PullRequest { name, stream: None, insecure: None };
        assert_eq!(serde_json::to_value(show).unwrap(), expected);
        assert_eq!(serde_json::to_value(delete).unwrap(), expected);
        assert_eq!(serde_json::to_value(pull).unwrap(), expected);

        let stored: ShowRequest = serde_json::from_str(r#"{"name":"gemma4"}"#).unwrap();
        assert_eq!(stored.name, "gemma4");
    }

    #[test]
    fn listed_and_running_models_keep_their_new_fields() {
        let listed: Model = serde_json::from_value(serde_json::json!({
            "name": "gemma4:cloud",
            "model": "gemma4:cloud",
            "remote_model": "gemma4",
            "remote_host": "https://ollama.com:443",
            "modified_at": "2025-10-03T23:34:03.409490317-07:00",
            "size": 3_338_801_804_u64,
            "digest": "a2af6cc3eb7f",
            "details": {"format": "gguf", "family": "gemma"},
            "capabilities": ["completion", "vision"]
        }))
        .unwrap();
        assert_eq!(listed.capabilities.unwrap(), ["completion", "vision"]);
        assert_eq!(listed.remote_model.as_deref(), Some("gemma4"));
        assert_eq!(listed.details.unwrap().quantization_level, "");

        let running: RunningModel = serde_json::from_value(serde_json::json!({
            "name": "gemma4",
            "model": "gemma4",
            "size": 6_591_830_464_u64,
            "digest": "a2af6cc3eb7f",
            "expires_at": "2025-10-17T16:47:07.93355-07:00",
            "size_vram": 5_333_539_264_u64,
            "context_length": 4096
        }))
        .unwrap();
        assert_eq!(running.context_length, Some(4096));
    }
}
