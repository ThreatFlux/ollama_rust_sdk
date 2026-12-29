//! Models of the OpenAI-compatible endpoints
//!
//! These cover the fields that Ollama documents for its `/v1` routes. Requests take any other field
//! through their `extra` method. The Responses endpoint has its own module,
//! [`responses`](crate::models::responses).

use crate::models::{
    chat::MessageRole,
    common::{KeepAlive, ResponseFormat, Tool},
    embedding::EmbedInput,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// Request for a chat completion
///
/// ```
/// use ollama_rust_sdk::models::openai::{ChatCompletionMessage, ChatCompletionRequest};
///
/// let request = ChatCompletionRequest::new("gemma4")
///     .message(ChatCompletionMessage::user("Say hello in one sentence."))
///     .reasoning_effort("low");
/// assert_eq!(request.messages.len(), 1);
/// ```
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[non_exhaustive]
pub struct ChatCompletionRequest {
    /// Model to use
    pub model: String,

    /// Conversation so far
    pub messages: Vec<ChatCompletionMessage>,

    /// Whether to stream; set by the method that sends the request
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream: Option<bool>,

    /// What a stream includes besides the generated text
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream_options: Option<StreamOptions>,

    /// Most tokens to generate, including reasoning
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_completion_tokens: Option<u32>,

    /// Random seed for repeatable output
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seed: Option<i64>,

    /// Sequences that end the generation
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stop: Vec<String>,

    /// Sampling temperature
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,

    /// Nucleus sampling threshold
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f64>,

    /// Penalty for tokens by how often they appeared
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frequency_penalty: Option<f64>,

    /// Penalty for tokens that appeared at all
    #[serde(skip_serializing_if = "Option::is_none")]
    pub presence_penalty: Option<f64>,

    /// Output format in OpenAI's shape
    #[serde(skip_serializing_if = "Option::is_none")]
    pub response_format: Option<Value>,

    /// Functions that the model may call
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<Tool>,

    /// How much the model thinks, as a level that it defines or "none"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reasoning_effort: Option<String>,

    /// How long to keep the model loaded, which is an Ollama extension
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keep_alive: Option<KeepAlive>,

    /// Fields that this type doesn't model
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Setters that the generation requests share.
macro_rules! sampling_setters {
    () => {
        /// Set the sampling temperature
        pub fn temperature(mut self, temperature: f64) -> Self {
            self.temperature = Some(temperature);
            self
        }

        /// Set the nucleus sampling threshold
        pub fn top_p(mut self, top_p: f64) -> Self {
            self.top_p = Some(top_p);
            self
        }

        /// Set a field that this type doesn't model
        ///
        /// Don't repeat a field that has its own method, because both would be sent.
        pub fn extra<K: Into<String>, V: Into<Value>>(mut self, name: K, value: V) -> Self {
            self.extra.insert(name.into(), value.into());
            self
        }
    };
}
pub(super) use sampling_setters;

/// Setters that the chat and text completion requests share.
macro_rules! completion_setters {
    () => {
        sampling_setters!();

        /// Set the random seed
        pub fn seed(mut self, seed: i64) -> Self {
            self.seed = Some(seed);
            self
        }

        /// Add a sequence that ends the generation
        pub fn stop<S: Into<String>>(mut self, stop: S) -> Self {
            self.stop.push(stop.into());
            self
        }

        /// Set the penalty for tokens by how often they appeared
        pub fn frequency_penalty(mut self, penalty: f64) -> Self {
            self.frequency_penalty = Some(penalty);
            self
        }

        /// Set the penalty for tokens that appeared at all
        pub fn presence_penalty(mut self, penalty: f64) -> Self {
            self.presence_penalty = Some(penalty);
            self
        }

        /// Send token usage in a last chunk that has no choices
        pub fn include_usage(mut self) -> Self {
            self.stream_options = Some(StreamOptions { include_usage: true });
            self
        }
    };
}

impl ChatCompletionRequest {
    /// Start a request for a model
    pub fn new<S: Into<String>>(model: S) -> Self {
        Self { model: model.into(), ..Self::default() }
    }

    /// Add a message
    pub fn message(mut self, message: ChatCompletionMessage) -> Self {
        self.messages.push(message);
        self
    }

    /// Set the most tokens to generate, including reasoning
    pub fn max_completion_tokens(mut self, max_tokens: u32) -> Self {
        self.max_completion_tokens = Some(max_tokens);
        self
    }

    /// Set the output format
    pub fn response_format(mut self, format: ResponseFormat) -> Self {
        self.response_format = Some(match format {
            ResponseFormat::Text => json!({"type": "text"}),
            ResponseFormat::Json => json!({"type": "json_object"}),
            ResponseFormat::Schema(schema) => {
                json!({"type": "json_schema", "json_schema": {"schema": schema}})
            }
        });
        self
    }

    /// Set the functions that the model may call
    pub fn tools(mut self, tools: Vec<Tool>) -> Self {
        self.tools = tools;
        self
    }

    /// Set how much the model thinks, as a level that it defines or "none"
    pub fn reasoning_effort<S: Into<String>>(mut self, effort: S) -> Self {
        self.reasoning_effort = Some(effort.into());
        self
    }

    /// Set how long to keep the model loaded
    pub fn keep_alive(mut self, keep_alive: KeepAlive) -> Self {
        self.keep_alive = Some(keep_alive);
        self
    }

    completion_setters!();
}

/// What a stream includes besides the generated text
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct StreamOptions {
    /// Whether to send token usage in a last chunk that has no choices
    pub include_usage: bool,
}

/// Message of a chat completion
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ChatCompletionMessage {
    /// Who wrote the message
    pub role: MessageRole,

    /// Text or parts of the message
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<MessageContent>,

    /// What the model reasoned before the content
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<String>,

    /// Function calls of the model
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_calls: Vec<FunctionToolCall>,

    /// ID of the function call that a tool message answers
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,

    /// Name of the function that a tool message answers for
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

impl ChatCompletionMessage {
    /// Create a message with text or parts
    pub fn new<C: Into<MessageContent>>(role: MessageRole, content: C) -> Self {
        Self { role, content: Some(content.into()), ..Self::default() }
    }

    /// Create a system message
    pub fn system<S: Into<String>>(text: S) -> Self {
        Self::new(MessageRole::System, text.into())
    }

    /// Create a user message
    pub fn user<S: Into<String>>(text: S) -> Self {
        Self::new(MessageRole::User, text.into())
    }

    /// Create an assistant message
    pub fn assistant<S: Into<String>>(text: S) -> Self {
        Self::new(MessageRole::Assistant, text.into())
    }

    /// Create a message with the result of a function call
    pub fn tool<I: Into<String>, S: Into<String>>(tool_call_id: I, result: S) -> Self {
        Self {
            tool_call_id: Some(tool_call_id.into()),
            ..Self::new(MessageRole::Tool, result.into())
        }
    }

    /// Text of the message, unless it has none or consists of parts
    pub fn text(&self) -> Option<&str> {
        match &self.content {
            Some(MessageContent::Text(text)) => Some(text),
            _ => None,
        }
    }
}

/// Content of a chat completion message
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
#[non_exhaustive]
pub enum MessageContent {
    /// Plain text
    Text(String),
    /// Text, images and audio
    Parts(Vec<ContentPart>),
}

impl From<String> for MessageContent {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

impl From<&str> for MessageContent {
    fn from(text: &str) -> Self {
        Self::Text(text.to_string())
    }
}

impl From<Vec<ContentPart>> for MessageContent {
    fn from(parts: Vec<ContentPart>) -> Self {
        Self::Parts(parts)
    }
}

/// Part of a chat completion message
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum ContentPart {
    /// Text
    Text {
        /// The text
        text: String,
    },
    /// Image
    ImageUrl {
        /// Where the image is
        image_url: ImageUrl,
    },
    /// Audio clip
    InputAudio {
        /// The clip
        input_audio: InputAudio,
    },
}

impl ContentPart {
    /// Create a text part
    pub fn text<S: Into<String>>(text: S) -> Self {
        Self::Text { text: text.into() }
    }

    /// Create an image part from base64 data
    ///
    /// Ollama accepts images as data URLs only, so there is no part for a web address.
    pub fn image_base64(media_type: &str, data: &str) -> Self {
        Self::ImageUrl { image_url: ImageUrl { url: format!("data:{media_type};base64,{data}") } }
    }

    /// Create an audio part from base64 data
    pub fn audio_base64<S: Into<String>>(data: S) -> Self {
        Self::InputAudio { input_audio: InputAudio { data: data.into() } }
    }
}

/// Image of a message part
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageUrl {
    /// Data URL of the image
    pub url: String,
}

/// Audio clip of a message part
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InputAudio {
    /// Base64-encoded clip
    pub data: String,
}

/// Function call of a chat completion
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct FunctionToolCall {
    /// ID to answer the call with
    #[serde(default)]
    pub id: String,

    /// Position among the calls of the message
    #[serde(default)]
    pub index: u32,

    /// Kind of the call, which is `function`
    #[serde(rename = "type", default)]
    pub call_type: String,

    /// The function and its arguments
    pub function: CalledFunction,
}

/// Function that a model called
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct CalledFunction {
    /// Name of the function
    #[serde(default)]
    pub name: String,

    /// Arguments as JSON text
    #[serde(default)]
    pub arguments: String,
}

impl CalledFunction {
    /// Read the arguments into a type
    ///
    /// # Errors
    /// Returns an error if the arguments don't fit the type.
    pub fn parse_arguments<T: serde::de::DeserializeOwned>(&self) -> crate::Result<T> {
        Ok(serde_json::from_str(&self.arguments)?)
    }
}

/// Reply to a chat completion request
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ChatCompletion {
    /// ID of the completion
    pub id: String,

    /// When the completion was created, in Unix seconds
    pub created: i64,

    /// Model that replied
    pub model: String,

    /// Replies, of which Ollama gives one
    pub choices: Vec<ChatCompletionChoice>,

    /// Tokens used
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<TokenUsage>,
}

impl ChatCompletion {
    /// Message of the first choice
    pub fn message(&self) -> Option<&ChatCompletionMessage> {
        self.choices.first().map(|choice| &choice.message)
    }
}

/// One reply of a chat completion
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ChatCompletionChoice {
    /// Position of the choice
    pub index: u32,

    /// The reply
    pub message: ChatCompletionMessage,

    /// Why the model stopped, such as `stop`, `length` or `tool_calls`
    #[serde(default)]
    pub finish_reason: Option<String>,
}

/// Piece of a streamed chat completion
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ChatCompletionChunk {
    /// ID of the completion
    pub id: String,

    /// When the completion was created, in Unix seconds
    pub created: i64,

    /// Model that replies
    pub model: String,

    /// New pieces of the replies, or none in the chunk with the usage
    #[serde(default)]
    pub choices: Vec<ChatCompletionChunkChoice>,

    /// Tokens used, in the last chunk if the request asked for it
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<TokenUsage>,
}

impl ChatCompletionChunk {
    /// New text of the first choice
    pub fn text(&self) -> Option<&str> {
        self.choices.first()?.delta.content.as_deref()
    }
}

/// New piece of one reply
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ChatCompletionChunkChoice {
    /// Position of the choice
    pub index: u32,

    /// What is new
    pub delta: ChatCompletionDelta,

    /// Why the model stopped, in the last piece
    #[serde(default)]
    pub finish_reason: Option<String>,
}

/// What a chunk adds to a message
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ChatCompletionDelta {
    /// Role, in the first piece
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<MessageRole>,

    /// New text
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,

    /// New reasoning
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<String>,

    /// New function calls, which Ollama sends whole
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_calls: Vec<FunctionToolCall>,
}

/// Tokens that a completion used
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct TokenUsage {
    /// Tokens in the prompt
    pub prompt_tokens: u64,

    /// Tokens generated, which embeddings don't report
    #[serde(default)]
    pub completion_tokens: u64,

    /// All tokens
    pub total_tokens: u64,

    /// Details of the prompt tokens
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_tokens_details: Option<CachedTokens>,
}

/// Tokens read from the prompt cache
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct CachedTokens {
    /// Number of tokens
    #[serde(default)]
    pub cached_tokens: u64,
}

/// Request for a text completion
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[non_exhaustive]
pub struct CompletionRequest {
    /// Model to use
    pub model: String,

    /// Text to continue
    pub prompt: String,

    /// Text after the insertion point, for models that fill in the middle
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suffix: Option<String>,

    /// Whether to stream; set by the method that sends the request
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream: Option<bool>,

    /// What a stream includes besides the generated text
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream_options: Option<StreamOptions>,

    /// Most tokens to generate
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<u32>,

    /// Random seed for repeatable output
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seed: Option<i64>,

    /// Sequences that end the generation
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stop: Vec<String>,

    /// Sampling temperature
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,

    /// Nucleus sampling threshold
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f64>,

    /// Penalty for tokens by how often they appeared
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frequency_penalty: Option<f64>,

    /// Penalty for tokens that appeared at all
    #[serde(skip_serializing_if = "Option::is_none")]
    pub presence_penalty: Option<f64>,

    /// Fields that this type doesn't model
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl CompletionRequest {
    /// Continue a prompt with a model
    pub fn new<M: Into<String>, P: Into<String>>(model: M, prompt: P) -> Self {
        Self { model: model.into(), prompt: prompt.into(), ..Self::default() }
    }

    /// Set the text after the insertion point
    pub fn suffix<S: Into<String>>(mut self, suffix: S) -> Self {
        self.suffix = Some(suffix.into());
        self
    }

    /// Set the most tokens to generate
    pub fn max_tokens(mut self, max_tokens: u32) -> Self {
        self.max_tokens = Some(max_tokens);
        self
    }

    completion_setters!();
}

/// Text completion, or one piece of a streamed one
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Completion {
    /// ID of the completion
    pub id: String,

    /// When the completion was created, in Unix seconds
    pub created: i64,

    /// Model that replied
    pub model: String,

    /// Completions, of which Ollama gives one
    #[serde(default)]
    pub choices: Vec<CompletionChoice>,

    /// Tokens used; in a stream only in the last piece, if the request asked for it
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<TokenUsage>,
}

impl Completion {
    /// Text of the first choice
    pub fn text(&self) -> Option<&str> {
        self.choices.first().map(|choice| choice.text.as_str())
    }
}

/// One text completion
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct CompletionChoice {
    /// Position of the choice
    pub index: u32,

    /// Generated text
    pub text: String,

    /// Why the model stopped
    #[serde(default)]
    pub finish_reason: Option<String>,
}

/// Request for embeddings
#[derive(Debug, Clone, Default, Serialize)]
#[non_exhaustive]
pub struct EmbeddingsRequest {
    /// Model to use
    pub model: String,

    /// Text or texts to embed
    pub input: EmbedInput,

    /// Number of dimensions to return
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dimensions: Option<u32>,
}

impl EmbeddingsRequest {
    /// Embed one or more texts with a model
    pub fn new<M: Into<String>, I: Into<EmbedInput>>(model: M, input: I) -> Self {
        Self { model: model.into(), input: input.into(), dimensions: None }
    }

    /// Set the number of dimensions to return
    pub fn dimensions(mut self, dimensions: u32) -> Self {
        self.dimensions = Some(dimensions);
        self
    }
}

/// Embeddings of one or more texts
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct EmbeddingList {
    /// Embeddings in the order of the texts
    pub data: Vec<Embedding>,

    /// Model that was used
    pub model: String,

    /// Tokens used
    #[serde(default)]
    pub usage: TokenUsage,
}

/// Embedding of one text
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Embedding {
    /// Position of the text
    pub index: u32,

    /// The vector
    pub embedding: Vec<f64>,
}

/// Models that the server offers
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct CompatibleModelList {
    /// The models, which is null when there are none
    #[serde(default, deserialize_with = "null_as_default")]
    pub data: Vec<CompatibleModel>,
}

/// Model that the server offers
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct CompatibleModel {
    /// Name of the model
    pub id: String,

    /// When the model was last modified, in Unix seconds
    #[serde(default)]
    pub created: i64,

    /// Ollama user who owns the model, or `library`
    #[serde(default)]
    pub owned_by: String,
}

/// Read a null as the type's default, which is how Go encodes an empty list.
pub(super) fn null_as_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::deserialize(deserializer)?.unwrap_or_default())
}
