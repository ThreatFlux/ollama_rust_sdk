//! Models of the OpenAI-compatible Responses endpoint

use crate::{
    error::OllamaError,
    models::{
        common::{ResponseFormat, Think, Tool},
        openai::{CachedTokens, null_as_default, sampling_setters},
    },
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// Request to the Responses endpoint
///
/// Ollama keeps no conversation state, so send the earlier items of a conversation again.
///
/// ```
/// use ollama_rust_sdk::models::responses::ResponsesRequest;
///
/// let request = ResponsesRequest::new("gemma4", "Say hello in one sentence.");
/// assert_eq!(serde_json::to_value(request).unwrap()["input"], "Say hello in one sentence.");
/// ```
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[non_exhaustive]
pub struct ResponsesRequest {
    /// Model to use
    pub model: String,

    /// Prompt or conversation
    pub input: ResponsesInput,

    /// System prompt
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instructions: Option<String>,

    /// Tools that the model may use, in OpenAI's shape
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<Value>,

    /// Whether to stream; set by the method that sends the request
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream: Option<bool>,

    /// Most tokens to generate
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_output_tokens: Option<u32>,

    /// Sampling temperature
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,

    /// Nucleus sampling threshold
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f64>,

    /// Whether and how much the model thinks, which is an Ollama extension
    #[serde(skip_serializing_if = "Option::is_none")]
    pub think: Option<Think>,

    /// Output format in OpenAI's shape
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<Value>,

    /// Fields that this type doesn't model, such as `reasoning` or `truncation`
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl ResponsesRequest {
    /// Start a request with a prompt or a conversation
    pub fn new<M: Into<String>, I: Into<ResponsesInput>>(model: M, input: I) -> Self {
        Self { model: model.into(), input: input.into(), ..Self::default() }
    }

    /// Set the system prompt
    pub fn instructions<S: Into<String>>(mut self, instructions: S) -> Self {
        self.instructions = Some(instructions.into());
        self
    }

    /// Add a function that the model may call
    pub fn function(mut self, tool: &Tool) -> Self {
        self.tools.push(json!({
            "type": tool.tool_type,
            "name": tool.function.name,
            "description": tool.function.description,
            "parameters": tool.function.parameters,
        }));
        self
    }

    /// Let the model search the web, where the account and model allow it
    pub fn web_search(mut self) -> Self {
        self.tools.push(json!({"type": "web_search"}));
        self
    }

    /// Set the most tokens to generate
    pub fn max_output_tokens(mut self, max_tokens: u32) -> Self {
        self.max_output_tokens = Some(max_tokens);
        self
    }

    /// Set whether and how much the model thinks
    pub fn think<T: Into<Think>>(mut self, think: T) -> Self {
        self.think = Some(think.into());
        self
    }

    /// Set the output format
    pub fn format(mut self, format: ResponseFormat) -> Self {
        let format = match format {
            ResponseFormat::Text => json!({"type": "text"}),
            ResponseFormat::Json => json!({"type": "json_object"}),
            ResponseFormat::Schema(schema) => {
                json!({"type": "json_schema", "name": "response", "schema": schema})
            }
        };
        self.text = Some(json!({"format": format}));
        self
    }

    sampling_setters!();
}

/// Input of a Responses request
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
#[non_exhaustive]
pub enum ResponsesInput {
    /// A prompt
    Text(String),
    /// A conversation
    Items(Vec<ResponsesInputItem>),
}

impl Default for ResponsesInput {
    fn default() -> Self {
        Self::Text(String::new())
    }
}

impl From<&str> for ResponsesInput {
    fn from(text: &str) -> Self {
        Self::Text(text.to_string())
    }
}

impl From<String> for ResponsesInput {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

impl From<Vec<ResponsesInputItem>> for ResponsesInput {
    fn from(items: Vec<ResponsesInputItem>) -> Self {
        Self::Items(items)
    }
}

/// Item of a conversation
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
#[non_exhaustive]
pub enum ResponsesInputItem {
    /// A message
    #[non_exhaustive]
    Message {
        /// `user`, `assistant`, `system` or `developer`
        role: String,
        /// Text of the message
        content: String,
    },
    /// An item that an earlier response returned
    Output(ResponsesOutputItem),
    /// Any other item, in OpenAI's shape
    Other(Value),
}

impl ResponsesInputItem {
    /// Create a message
    pub fn message<R: Into<String>, S: Into<String>>(role: R, text: S) -> Self {
        Self::Message { role: role.into(), content: text.into() }
    }

    /// Create a user message
    pub fn user<S: Into<String>>(text: S) -> Self {
        Self::message("user", text)
    }

    /// Create the result of a function call
    pub fn function_call_output(call_id: &str, output: &str) -> Self {
        Self::Other(json!({"type": "function_call_output", "call_id": call_id, "output": output}))
    }
}

impl From<ResponsesOutputItem> for ResponsesInputItem {
    fn from(item: ResponsesOutputItem) -> Self {
        Self::Output(item)
    }
}

/// Reply of the Responses endpoint
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ResponsesResponse {
    /// ID of the response
    pub id: String,

    /// When the response was created, in Unix seconds
    pub created_at: i64,

    /// State of the response, such as `completed`, `incomplete` or `failed`
    pub status: String,

    /// Model that replied
    pub model: String,

    /// Messages, function calls and reasoning
    #[serde(deserialize_with = "null_as_default")]
    pub output: Vec<ResponsesOutputItem>,

    /// Why the response failed
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<ResponsesError>,

    /// Why the response is incomplete
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub incomplete_details: Option<Value>,

    /// Tokens used
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<ResponsesUsage>,
}

impl ResponsesResponse {
    /// Text of all messages, joined
    pub fn output_text(&self) -> String {
        self.output
            .iter()
            .filter(|item| item.item_type == "message")
            .flat_map(|item| &item.content)
            .filter_map(|content| content.text.as_deref())
            .collect()
    }

    /// Function calls to answer
    pub fn function_calls(&self) -> impl Iterator<Item = &ResponsesOutputItem> {
        self.output.iter().filter(|item| item.item_type == "function_call")
    }
}

/// Item of a response
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ResponsesOutputItem {
    /// ID of the item
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,

    /// Kind of the item, such as `message`, `function_call` or `reasoning`
    #[serde(rename = "type")]
    pub item_type: String,

    /// Role of a message
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,

    /// Content of a message
    #[serde(default, skip_serializing_if = "Vec::is_empty", deserialize_with = "null_as_default")]
    pub content: Vec<ResponsesContent>,

    /// ID to answer a function call with
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub call_id: Option<String>,

    /// Name of a called function
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,

    /// Arguments of a function call, as JSON text
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arguments: Option<Value>,

    /// Everything else, which is needed to send the item back unchanged
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl ResponsesOutputItem {
    /// Read the arguments of a function call into a type
    ///
    /// # Errors
    /// Returns an error if the item has no arguments or they don't fit the type.
    pub fn parse_arguments<T: serde::de::DeserializeOwned>(&self) -> crate::Result<T> {
        match &self.arguments {
            Some(Value::String(text)) => Ok(serde_json::from_str(text)?),
            Some(arguments) => Ok(T::deserialize(arguments)?),
            None => Err(OllamaError::InvalidResponse(format!(
                "The {} item has no arguments",
                self.item_type
            ))),
        }
    }
}

/// Content of a response message
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ResponsesContent {
    /// Kind of the content, such as `output_text`
    #[serde(rename = "type")]
    pub content_type: String,

    /// The text
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,

    /// Everything else, such as annotations
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Why a response failed
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ResponsesError {
    /// Code of the error
    #[serde(default)]
    pub code: Option<String>,

    /// Explanation
    #[serde(default)]
    pub message: String,
}

/// Tokens that a response used
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ResponsesUsage {
    /// Tokens in the input
    pub input_tokens: u64,

    /// Tokens generated
    pub output_tokens: u64,

    /// All tokens
    pub total_tokens: u64,

    /// Details of the input tokens
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_tokens_details: Option<CachedTokens>,
}

/// Event of a streamed response
///
/// The fields that are set depend on the event type.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ResponsesEvent {
    /// Kind of the event, such as `response.output_text.delta` or `response.completed`
    #[serde(rename = "type")]
    pub event_type: String,

    /// New text, reasoning or arguments
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delta: Option<String>,

    /// Item that was added or finished
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<ResponsesOutputItem>,

    /// The response so far, or the whole one in the last event
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response: Option<ResponsesResponse>,

    /// Everything else, such as indices
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl ResponsesEvent {
    /// New text of the reply, if this event brings some
    pub fn output_text_delta(&self) -> Option<&str> {
        (self.event_type == "response.output_text.delta").then_some(self.delta.as_deref())?
    }

    /// Get the response from the last event of a stream, if it is a completed one
    ///
    /// The output so far of a response that did not complete stays in `response`.
    ///
    /// # Errors
    /// Returns a `StreamError` with the reason if the response failed or is incomplete, or if this is
    /// not the last event, and an `InvalidResponse` if a completed event carries no response.
    pub fn completed(&self) -> crate::Result<&ResponsesResponse> {
        let response = self.response.as_ref();
        match self.event_type.as_str() {
            "response.completed" => response.ok_or_else(|| {
                OllamaError::InvalidResponse("The completed event has no response".to_string())
            }),
            "response.failed" => {
                let message = response
                    .and_then(|response| response.error.as_ref())
                    .map_or("The response failed", |error| error.message.as_str());
                Err(OllamaError::StreamError(message.to_string()))
            }
            "response.incomplete" => {
                let reason = response
                    .and_then(|response| response.incomplete_details.as_ref())
                    .and_then(|details| details["reason"].as_str())
                    .unwrap_or("no reason given");
                Err(OllamaError::StreamError(format!("The response is incomplete: {reason}")))
            }
            other => Err(OllamaError::StreamError(format!(
                "The stream ended with the event \"{other}\", which is not a final one"
            ))),
        }
    }

    /// Whether this is the last event
    pub fn is_final(&self) -> bool {
        matches!(
            self.event_type.as_str(),
            "response.completed" | "response.failed" | "response.incomplete"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_are_read_from_text_or_an_object_and_never_made_up() {
        let item = |item: Value| serde_json::from_value::<ResponsesOutputItem>(item).unwrap();
        for arguments in [json!("{\"city\":\"Oslo\"}"), json!({"city": "Oslo"})] {
            let call = item(json!({"type": "function_call", "arguments": arguments}));
            assert_eq!(call.parse_arguments::<Value>().unwrap(), json!({"city": "Oslo"}));
        }

        for without in
            [json!({"type": "message"}), json!({"type": "function_call", "arguments": null})]
        {
            let without = item(without);
            assert!(matches!(
                without.parse_arguments::<Value>(),
                Err(OllamaError::InvalidResponse(_))
            ));
            assert!(without.parse_arguments::<Option<String>>().is_err());
        }
    }
}
