//! Chat API request and response models

use crate::models::common::{KeepAlive, Options, ResponseFormat, Think, Tool, ToolCall};
use crate::models::logprobs::Logprob;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};

/// Role of a message in a chat conversation
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MessageRole {
    /// System message that provides context
    System,
    /// User message
    #[default]
    User,
    /// Assistant/AI response
    Assistant,
    /// Tool/function call result
    Tool,
}

impl std::fmt::Display for MessageRole {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::System => write!(f, "system"),
            Self::User => write!(f, "user"),
            Self::Assistant => write!(f, "assistant"),
            Self::Tool => write!(f, "tool"),
        }
    }
}

/// A message in a chat conversation
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ChatMessage {
    /// Role of the message sender
    pub role: MessageRole,

    /// Content of the message
    #[serde(default)]
    pub content: String,

    /// What a thinking model reasoned before the content
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thinking: Option<String>,

    /// Images associated with the message (for multimodal models)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub images: Option<Vec<String>>,

    /// Tool calls made by the assistant
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<ToolCall>>,

    /// Name of the tool that produced the content (for tool response messages)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_name: Option<String>,

    /// Tool call ID (for tool response messages)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
}

impl ChatMessage {
    /// Create a new system message
    pub fn system<S: Into<String>>(content: S) -> Self {
        Self { role: MessageRole::System, content: content.into(), ..Self::default() }
    }

    /// Create a new user message
    pub fn user<S: Into<String>>(content: S) -> Self {
        Self { role: MessageRole::User, content: content.into(), ..Self::default() }
    }

    /// Create a new assistant message
    pub fn assistant<S: Into<String>>(content: S) -> Self {
        Self { role: MessageRole::Assistant, content: content.into(), ..Self::default() }
    }

    /// Create a new tool message
    pub fn tool<S: Into<String>>(content: S, tool_call_id: S) -> Self {
        Self {
            role: MessageRole::Tool,
            content: content.into(),
            tool_call_id: Some(tool_call_id.into()),
            ..Self::default()
        }
    }

    /// Create a tool message that names the tool, as Ollama's tool-calling guide shows
    ///
    /// Add [`with_tool_call_id`](Self::with_tool_call_id) when the call has an ID.
    pub fn tool_result<N: Into<String>, S: Into<String>>(tool_name: N, content: S) -> Self {
        Self {
            role: MessageRole::Tool,
            content: content.into(),
            tool_name: Some(tool_name.into()),
            ..Self::default()
        }
    }

    /// Set the ID of the tool call that this message answers
    pub fn with_tool_call_id<S: Into<String>>(mut self, tool_call_id: S) -> Self {
        self.tool_call_id = Some(tool_call_id.into());
        self
    }

    /// Add images to the message
    pub fn with_images(mut self, images: Vec<String>) -> Self {
        self.images = Some(images);
        self
    }

    /// Add tool calls to the message
    pub fn with_tool_calls(mut self, tool_calls: Vec<ToolCall>) -> Self {
        self.tool_calls = Some(tool_calls);
        self
    }
}

/// Request for chat completion
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ChatRequest {
    /// Model to use for chat
    pub model: String,

    /// List of messages in the conversation
    pub messages: Vec<ChatMessage>,

    /// Enable or disable streaming
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream: Option<bool>,

    /// Additional generation options
    #[serde(skip_serializing_if = "Option::is_none")]
    pub options: Option<Options>,

    /// Response format
    #[serde(skip_serializing_if = "ResponseFormat::is_unset")]
    pub format: Option<ResponseFormat>,

    /// How long to keep the model loaded
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keep_alive: Option<KeepAlive>,

    /// Available tools/functions
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<Tool>>,

    /// Tool choice strategy, which Ollama's native chat endpoint ignores
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_choice: Option<ToolChoice>,

    /// Whether and how much the model thinks before it answers
    #[serde(skip_serializing_if = "Option::is_none")]
    pub think: Option<Think>,

    /// Whether to shorten a prompt that exceeds the context window instead of failing
    #[serde(skip_serializing_if = "Option::is_none")]
    pub truncate: Option<bool>,

    /// Whether to drop the oldest tokens when the context window fills up instead of stopping
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shift: Option<bool>,

    /// Whether to return the log probability of each generated token
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logprobs: Option<bool>,

    /// How many of the most likely tokens to return per position, from 0 to 20
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_logprobs: Option<u32>,
}

/// Tool choice strategy
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ToolChoice {
    /// Automatically choose when to use tools
    Auto(String), // "auto"
    /// Never use tools
    None(String), // "none"
    /// Always use tools
    Required(String), // "required"
    /// Use a specific tool
    Specific {
        #[serde(rename = "type")]
        tool_type: String,
        function: FunctionChoice,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FunctionChoice {
    pub name: String,
}

impl ChatRequest {
    /// Create a new chat request
    pub fn new<S: Into<String>>(model: S) -> Self {
        Self { model: model.into(), ..Default::default() }
    }

    /// Add a message to the conversation
    pub fn add_message(mut self, message: ChatMessage) -> Self {
        self.messages.push(message);
        self
    }

    /// Add a system message
    pub fn add_system_message<S: Into<String>>(mut self, content: S) -> Self {
        self.messages.push(ChatMessage::system(content));
        self
    }

    /// Add a user message
    pub fn add_user_message<S: Into<String>>(mut self, content: S) -> Self {
        self.messages.push(ChatMessage::user(content));
        self
    }

    /// Add an assistant message
    pub fn add_assistant_message<S: Into<String>>(mut self, content: S) -> Self {
        self.messages.push(ChatMessage::assistant(content));
        self
    }

    /// Set whether to stream the response
    pub fn stream(mut self, stream: bool) -> Self {
        self.stream = Some(stream);
        self
    }

    /// Set generation options
    pub fn options(mut self, options: Options) -> Self {
        self.options = Some(options);
        self
    }

    /// Set available tools
    pub fn tools(mut self, tools: Vec<Tool>) -> Self {
        self.tools = Some(tools);
        self
    }

    /// Set tool choice strategy, which Ollama's native chat endpoint ignores
    pub fn tool_choice(mut self, choice: ToolChoice) -> Self {
        self.tool_choice = Some(choice);
        self
    }

    /// Set whether and how much the model thinks before it answers
    pub fn think<T: Into<Think>>(mut self, think: T) -> Self {
        self.think = Some(think.into());
        self
    }
}

/// Response from chat completion
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ChatResponse {
    /// The model that was used
    pub model: String,

    /// The generated message
    pub message: ChatMessage,

    /// When the server created this response
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created_at: Option<Timestamp>,

    /// Whether this is the final response
    pub done: bool,

    /// Why the model stopped, such as `stop` or `length`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub done_reason: Option<String>,

    /// Log probabilities of the generated tokens, if the request asked for them
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logprobs: Option<Vec<Logprob>>,

    /// Total duration in nanoseconds
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_duration: Option<u64>,

    /// Load duration in nanoseconds
    #[serde(skip_serializing_if = "Option::is_none")]
    pub load_duration: Option<u64>,

    /// Prompt evaluation count
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt_eval_count: Option<u32>,

    /// Prompt tokens read from the cache, which are part of `prompt_eval_count`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt_eval_cached_count: Option<u32>,

    /// Prompt evaluation duration in nanoseconds, without the cached tokens
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt_eval_duration: Option<u64>,

    /// Evaluation count
    #[serde(skip_serializing_if = "Option::is_none")]
    pub eval_count: Option<u32>,

    /// Evaluation duration in nanoseconds
    #[serde(skip_serializing_if = "Option::is_none")]
    pub eval_duration: Option<u64>,
}

impl ChatResponse {
    /// Get the assistant's response content
    pub fn content(&self) -> &str {
        &self.message.content
    }

    /// Get what the model reasoned before the content, if it returned any
    pub fn thinking(&self) -> Option<&str> {
        self.message.thinking.as_deref()
    }

    /// Check if the message has tool calls
    pub fn has_tool_calls(&self) -> bool {
        self.message.tool_calls.is_some()
    }

    /// Get tool calls if any
    pub fn tool_calls(&self) -> Option<&Vec<ToolCall>> {
        self.message.tool_calls.as_ref()
    }

    /// Get tokens per second for evaluation
    pub fn eval_rate(&self) -> Option<f64> {
        match (self.eval_count, self.eval_duration) {
            (Some(count), Some(duration)) if duration > 0 => {
                Some(f64::from(count) / (duration as f64 / 1e9))
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_message_creation() {
        let system_msg = ChatMessage::system("You are a helpful assistant");
        assert_eq!(system_msg.role, MessageRole::System);
        assert_eq!(system_msg.content, "You are a helpful assistant");

        let user_msg = ChatMessage::user("Hello");
        assert_eq!(user_msg.role, MessageRole::User);
        assert_eq!(user_msg.content, "Hello");

        let assistant_msg = ChatMessage::assistant("Hi there!");
        assert_eq!(assistant_msg.role, MessageRole::Assistant);
        assert_eq!(assistant_msg.content, "Hi there!");
    }

    #[test]
    fn test_chat_request_builder() {
        let request = ChatRequest::new("test-model")
            .add_system_message("You are helpful")
            .add_user_message("Hello")
            .stream(true);

        assert_eq!(request.model, "test-model");
        assert_eq!(request.messages.len(), 2);
        assert_eq!(request.messages[0].role, MessageRole::System);
        assert_eq!(request.messages[1].role, MessageRole::User);
        assert_eq!(request.stream, Some(true));
    }

    #[test]
    fn test_message_role_display() {
        assert_eq!(MessageRole::System.to_string(), "system");
        assert_eq!(MessageRole::User.to_string(), "user");
        assert_eq!(MessageRole::Assistant.to_string(), "assistant");
        assert_eq!(MessageRole::Tool.to_string(), "tool");
    }

    #[test]
    fn a_tool_calling_turn_survives_the_round_trip() {
        // The follow-up request of Ollama's tool-calling guide.
        let messages = serde_json::json!([
            {"role": "user", "content": "What is the temperature in New York and London?"},
            {
                "role": "assistant",
                "content": "",
                "thinking": "I need both temperatures.",
                "tool_calls": [
                    {
                        "type": "function",
                        "function": {
                            "index": 0,
                            "name": "get_temperature",
                            "arguments": {"city": "New York"}
                        }
                    },
                    {
                        "id": "call_2",
                        "function": {
                            "index": 1,
                            "name": "get_temperature",
                            "arguments": {"city": "London"}
                        }
                    }
                ]
            },
            {"role": "tool", "tool_name": "get_temperature", "content": "22°C"},
            {
                "role": "tool",
                "tool_name": "get_temperature",
                "content": "15°C",
                "tool_call_id": "call_2"
            }
        ]);
        let parsed: Vec<ChatMessage> = serde_json::from_value(messages.clone()).unwrap();
        assert_eq!(parsed[1].tool_calls.as_ref().unwrap()[1].function.index, Some(1));
        assert_eq!(serde_json::to_value(&parsed).unwrap(), messages);

        let built = [
            ChatMessage::tool_result("get_temperature", "22°C"),
            ChatMessage::tool_result("get_temperature", "15°C").with_tool_call_id("call_2"),
        ];
        assert_eq!(
            serde_json::to_value(built).unwrap(),
            serde_json::json!(messages.as_array().unwrap()[2..])
        );
    }

    #[test]
    fn a_message_without_content_is_accepted() {
        let message: ChatMessage = serde_json::from_str(r#"{"role":"assistant"}"#).unwrap();
        assert_eq!(message.content, "");
    }

    #[test]
    fn think_is_a_boolean_or_a_level_and_absent_by_default() {
        let wire = |request: ChatRequest| serde_json::to_value(request).unwrap();
        assert!(wire(ChatRequest::new("qwen3")).get("think").is_none());
        assert_eq!(wire(ChatRequest::new("qwen3").think(false))["think"], false);
        assert_eq!(wire(ChatRequest::new("gpt-oss").think("low"))["think"], "low");
        assert!(serde_json::from_str::<Think>("75").is_err());
    }
}
