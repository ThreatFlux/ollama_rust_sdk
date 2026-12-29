//! Models of the Anthropic-compatible endpoint
//!
//! These cover the fields that Ollama documents for `/v1/messages`. A request takes any other field
//! through [`MessagesRequest::extra`].

use crate::models::{common::Tool, openai::null_as_default};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error as _};
use serde_json::{Map, Value, json};

/// Request for a message
///
/// ```
/// use ollama_rust_sdk::models::anthropic::{InputMessage, MessagesRequest};
///
/// let request = MessagesRequest::new("gemma4", 1024)
///     .system("Be brief.")
///     .message(InputMessage::user("Say hello in one sentence."));
/// assert_eq!(request.max_tokens, 1024);
/// ```
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[non_exhaustive]
pub struct MessagesRequest {
    /// Model to use
    pub model: String,

    /// Most tokens to generate
    pub max_tokens: u32,

    /// Conversation so far
    pub messages: Vec<InputMessage>,

    /// System prompt
    #[serde(skip_serializing_if = "Option::is_none")]
    pub system: Option<BlockContent>,

    /// Whether to stream; set by the method that sends the request
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream: Option<bool>,

    /// Sampling temperature
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,

    /// Nucleus sampling threshold
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f64>,

    /// Number of candidates to sample from
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_k: Option<u32>,

    /// Sequences that end the generation
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stop_sequences: Vec<String>,

    /// Tools that the model may use, in Anthropic's shape
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<Value>,

    /// Whether the model thinks
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thinking: Option<Thinking>,

    /// How much effort the model makes
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_config: Option<OutputConfig>,

    /// Fields that this type doesn't model
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl MessagesRequest {
    /// Start a request for a model that generates at most `max_tokens`
    pub fn new<S: Into<String>>(model: S, max_tokens: u32) -> Self {
        Self { model: model.into(), max_tokens, ..Self::default() }
    }

    /// Add a message
    pub fn message(mut self, message: InputMessage) -> Self {
        self.messages.push(message);
        self
    }

    /// Set the system prompt
    pub fn system<C: Into<BlockContent>>(mut self, system: C) -> Self {
        self.system = Some(system.into());
        self
    }

    /// Set the sampling temperature
    pub const fn temperature(mut self, temperature: f64) -> Self {
        self.temperature = Some(temperature);
        self
    }

    /// Set the nucleus sampling threshold
    pub const fn top_p(mut self, top_p: f64) -> Self {
        self.top_p = Some(top_p);
        self
    }

    /// Set the number of candidates to sample from
    pub const fn top_k(mut self, top_k: u32) -> Self {
        self.top_k = Some(top_k);
        self
    }

    /// Add a sequence that ends the generation
    pub fn stop_sequence<S: Into<String>>(mut self, sequence: S) -> Self {
        self.stop_sequences.push(sequence.into());
        self
    }

    /// Add a function that the model may call
    pub fn tool(mut self, tool: &Tool) -> Self {
        self.tools.push(json!({
            "name": tool.function.name,
            "description": tool.function.description,
            "input_schema": tool.function.parameters,
        }));
        self
    }

    /// Set whether the model thinks
    pub const fn thinking(mut self, thinking: Thinking) -> Self {
        self.thinking = Some(thinking);
        self
    }

    /// Set how much effort the model makes, as a level that it defines
    pub fn effort<S: Into<String>>(mut self, effort: S) -> Self {
        self.output_config = Some(OutputConfig { effort: Some(effort.into()) });
        self
    }

    /// Set a field that this type doesn't model
    ///
    /// Don't repeat a field that has its own method, because both would be sent.
    pub fn extra<K: Into<String>, V: Into<Value>>(mut self, name: K, value: V) -> Self {
        self.extra.insert(name.into(), value.into());
        self
    }
}

/// Whether a model thinks before it replies
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
#[non_exhaustive]
pub enum Thinking {
    /// Think
    Enabled,
    /// Don't think, or as little as the model allows
    Disabled,
}

/// How a model works on its reply
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct OutputConfig {
    /// Level of effort
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
}

/// Message of a conversation
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct InputMessage {
    /// `user` or `assistant`
    pub role: String,

    /// What the message says
    pub content: BlockContent,
}

impl InputMessage {
    /// Create a message with text or blocks
    pub fn new<R: Into<String>, C: Into<BlockContent>>(role: R, content: C) -> Self {
        Self { role: role.into(), content: content.into() }
    }

    /// Create a user message with text or blocks
    pub fn user<C: Into<BlockContent>>(content: C) -> Self {
        Self::new("user", content)
    }

    /// Create an assistant message with text or blocks, such as the content of an earlier reply
    pub fn assistant<C: Into<BlockContent>>(content: C) -> Self {
        Self::new("assistant", content)
    }
}

/// Text, or blocks of several kinds
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
#[non_exhaustive]
pub enum BlockContent {
    /// Plain text
    Text(String),
    /// Blocks
    Blocks(Vec<ContentBlock>),
}

impl From<String> for BlockContent {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

impl From<&str> for BlockContent {
    fn from(text: &str) -> Self {
        Self::Text(text.to_string())
    }
}

impl From<Vec<ContentBlock>> for BlockContent {
    fn from(blocks: Vec<ContentBlock>) -> Self {
        Self::Blocks(blocks)
    }
}

/// Block of a message
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", remote = "Self")]
#[non_exhaustive]
pub enum ContentBlock {
    /// Text
    #[non_exhaustive]
    Text {
        /// The text
        #[serde(default)]
        text: String,
        /// Sources of the text, in Anthropic's shape
        #[serde(
            default,
            skip_serializing_if = "Vec::is_empty",
            deserialize_with = "null_as_default"
        )]
        citations: Vec<Value>,
    },
    /// Image
    #[non_exhaustive]
    Image {
        /// The image
        source: ImageSource,
    },
    /// Function call of the model
    #[non_exhaustive]
    ToolUse {
        /// ID to answer the call with
        id: String,
        /// Name of the function
        name: String,
        /// Arguments
        #[serde(default)]
        input: Map<String, Value>,
    },
    /// Result of a function call
    #[non_exhaustive]
    ToolResult {
        /// ID of the call
        tool_use_id: String,
        /// The result
        #[serde(default, skip_serializing_if = "Option::is_none")]
        content: Option<BlockContent>,
        /// Whether the call failed
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        is_error: bool,
    },
    /// What the model thought
    #[non_exhaustive]
    Thinking {
        /// The thoughts
        #[serde(default)]
        thinking: String,
        /// Signature that goes back with the block
        #[serde(default, skip_serializing_if = "String::is_empty")]
        signature: String,
    },
    /// A block that this version doesn't know, which goes back unchanged
    #[serde(untagged, skip_deserializing)]
    Other(Value),
}

impl Serialize for ContentBlock {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        Self::serialize(self, serializer)
    }
}

impl<'de> Deserialize<'de> for ContentBlock {
    /// Keep a block of an unknown type, but refuse a damaged one of a known type.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let block = Value::deserialize(deserializer)?;
        match block["type"].as_str() {
            Some("text" | "image" | "tool_use" | "tool_result" | "thinking") => {
                Self::deserialize(block).map_err(D::Error::custom)
            }
            Some(_) => Ok(Self::Other(block)),
            None => Err(D::Error::missing_field("type")),
        }
    }
}

impl ContentBlock {
    /// Create a text block
    pub fn text<S: Into<String>>(text: S) -> Self {
        Self::Text { text: text.into(), citations: Vec::new() }
    }

    /// Create an image block from base64 data
    pub fn image_base64<M: Into<String>, D: Into<String>>(media_type: M, data: D) -> Self {
        Self::Image {
            source: ImageSource {
                source_type: "base64".to_string(),
                media_type: media_type.into(),
                data: data.into(),
            },
        }
    }

    /// Create the result of a function call
    pub fn tool_result<I: Into<String>, C: Into<BlockContent>>(tool_use_id: I, content: C) -> Self {
        Self::ToolResult {
            tool_use_id: tool_use_id.into(),
            content: Some(content.into()),
            is_error: false,
        }
    }

    /// Create the result of a function call that failed
    pub fn tool_error<I: Into<String>, C: Into<BlockContent>>(tool_use_id: I, content: C) -> Self {
        Self::ToolResult {
            tool_use_id: tool_use_id.into(),
            content: Some(content.into()),
            is_error: true,
        }
    }
}

/// Image data
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ImageSource {
    /// Kind of the source, which is `base64`
    #[serde(rename = "type")]
    pub source_type: String,

    /// Media type, such as `image/png`
    #[serde(default)]
    pub media_type: String,

    /// Base64-encoded image
    #[serde(default)]
    pub data: String,
}

/// Reply to a message request
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct MessagesResponse {
    /// ID of the message
    pub id: String,

    /// Model that replied
    pub model: String,

    /// Text, thinking and function calls
    #[serde(deserialize_with = "null_as_default")]
    pub content: Vec<ContentBlock>,

    /// Why the model stopped: `end_turn`, `max_tokens` or `tool_use`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop_reason: Option<String>,

    /// Tokens used
    #[serde(default)]
    pub usage: MessagesUsage,
}

impl MessagesResponse {
    /// Text of all blocks, joined
    pub fn text(&self) -> String {
        self.content
            .iter()
            .filter_map(|block| match block {
                ContentBlock::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }
}

/// Tokens that a message used
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct MessagesUsage {
    /// Prompt tokens that were not read from the cache
    #[serde(default)]
    pub input_tokens: u64,

    /// Prompt tokens read from the cache, if the server reports them
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_read_input_tokens: Option<u64>,

    /// Tokens generated
    #[serde(default)]
    pub output_tokens: u64,
}

/// Event of a streamed message
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum MessagesEvent {
    /// The message starts, without content
    #[non_exhaustive]
    MessageStart {
        /// The empty message
        message: MessagesResponse,
    },
    /// A block starts
    #[non_exhaustive]
    ContentBlockStart {
        /// Position of the block
        index: u32,
        /// The empty block
        content_block: ContentBlock,
    },
    /// A block grows
    #[non_exhaustive]
    ContentBlockDelta {
        /// Position of the block
        index: u32,
        /// What is new
        delta: BlockDelta,
    },
    /// A block ends
    #[non_exhaustive]
    ContentBlockStop {
        /// Position of the block
        index: u32,
    },
    /// The message stops
    #[non_exhaustive]
    MessageDelta {
        /// Why it stops
        delta: StopDetails,
        /// Tokens used by the whole message
        #[serde(default)]
        usage: MessagesUsage,
    },
    /// The end of the stream
    MessageStop,
    /// Sign that the connection is alive
    Ping,
    /// An event that this version doesn't know
    #[serde(other)]
    Unknown,
}

impl MessagesEvent {
    /// New text, if this event brings some
    pub fn text(&self) -> Option<&str> {
        match self {
            Self::ContentBlockDelta { delta: BlockDelta::TextDelta { text }, .. } => Some(text),
            _ => None,
        }
    }
}

/// What an event adds to a block
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum BlockDelta {
    /// More text
    #[non_exhaustive]
    TextDelta {
        /// The new text
        #[serde(default)]
        text: String,
    },
    /// More of a function call's arguments
    #[non_exhaustive]
    InputJsonDelta {
        /// Part of the JSON text
        #[serde(default)]
        partial_json: String,
    },
    /// More thoughts
    #[non_exhaustive]
    ThinkingDelta {
        /// The new thoughts
        #[serde(default)]
        thinking: String,
    },
    /// Signature of the thoughts
    #[non_exhaustive]
    SignatureDelta {
        /// The signature
        #[serde(default)]
        signature: String,
    },
    /// An addition that this version doesn't know
    #[serde(other)]
    Unknown,
}

/// Why a streamed message stops
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct StopDetails {
    /// Why the model stopped: `end_turn`, `max_tokens` or `tool_use`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop_reason: Option<String>,
}
