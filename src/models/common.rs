//! Common types shared across different API models

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Generation options that can be applied to various requests
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Options {
    /// Number of tokens to predict
    #[serde(skip_serializing_if = "Option::is_none")]
    pub num_predict: Option<i32>,

    /// Sets the random number seed to use for generation
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seed: Option<i32>,

    /// The temperature of the model. Increasing the temperature will make the model answer more creatively. (0.1 to 2.0)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,

    /// Sets the size of the context window used to generate the next token (default: 2048)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub num_ctx: Option<i32>,

    /// Works together with top_p. A higher value (e.g. 100) will give more diverse answers, whereas a lower value (e.g. 10) will be more conservative. (1 to 100)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_k: Option<i32>,

    /// Works together with top_k. A higher value (e.g. 0.95) will lead to more diverse text, while a lower value (e.g. 0.5) will generate more focused and conservative text. (0.1 to 1.0)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f64>,

    /// Drops tokens less likely than this share of the most likely token's probability. (0.0 to 1.0)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_p: Option<f64>,

    /// Tail free sampling is used to reduce the impact of less probable tokens from the output. (0.1 to 1.0)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tfs_z: Option<f64>,

    /// Typical P is used to reduce the impact of less probable tokens from the output. (0.1 to 1.0)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub typical_p: Option<f64>,

    /// Sets how far back for the model to look back to prevent repetition. (0 = disabled)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repeat_last_n: Option<i32>,

    /// Sets how strongly to penalize repetitions. (0.0 to 2.0)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repeat_penalty: Option<f64>,

    /// Positive values penalize new tokens based on whether they appear in the text so far
    #[serde(skip_serializing_if = "Option::is_none")]
    pub presence_penalty: Option<f64>,

    /// Positive values penalize new tokens based on their existing frequency in the text so far
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frequency_penalty: Option<f64>,

    /// Enable Mirostat sampling for controlling perplexity. (0 = disabled, 1 = Mirostat, 2 = Mirostat 2.0)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mirostat: Option<i32>,

    /// Controls the balance between coherence and diversity of the output. (1.0 to 10.0)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mirostat_tau: Option<f64>,

    /// Influences how quickly the algorithm responds to feedback from the generated text. (0.1 to 1.0)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mirostat_eta: Option<f64>,

    /// Penalize newlines in the output
    #[serde(skip_serializing_if = "Option::is_none")]
    pub penalize_newline: Option<bool>,

    /// Sequences where the API will stop generating further tokens
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stop: Option<Vec<String>>,

    /// Enable or disable the use of a GPU for the model
    #[serde(skip_serializing_if = "Option::is_none")]
    pub numa: Option<bool>,

    /// Sets the number of threads to use during computation
    #[serde(skip_serializing_if = "Option::is_none")]
    pub num_thread: Option<i32>,

    /// Sets the number of tokens to keep from the initial prompt
    #[serde(skip_serializing_if = "Option::is_none")]
    pub num_keep: Option<i32>,

    /// Sets the batch size for prompt processing (default 512)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub num_batch: Option<i32>,

    /// The number of GPUs to use for the model
    #[serde(skip_serializing_if = "Option::is_none")]
    pub num_gpu: Option<i32>,

    /// The main GPU to use for the model
    #[serde(skip_serializing_if = "Option::is_none")]
    pub main_gpu: Option<i32>,

    /// Enable low VRAM mode
    #[serde(skip_serializing_if = "Option::is_none")]
    pub low_vram: Option<bool>,

    /// Enable F16 key-value cache
    #[serde(skip_serializing_if = "Option::is_none")]
    pub f16_kv: Option<bool>,

    /// Return logits for all tokens in the vocabulary
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logits_all: Option<bool>,

    /// Load only the vocabulary, not the weights
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vocab_only: Option<bool>,

    /// Use memory mapping for file access
    #[serde(skip_serializing_if = "Option::is_none")]
    pub use_mmap: Option<bool>,

    /// Use memory locking to keep the model in RAM
    #[serde(skip_serializing_if = "Option::is_none")]
    pub use_mlock: Option<bool>,
}

impl Options {
    /// Create a new Options struct with default values
    pub fn new() -> Self {
        Self::default()
    }

    /// Set temperature (0.1 to 2.0)
    pub fn temperature(mut self, temperature: f64) -> Self {
        self.temperature = Some(temperature);
        self
    }

    /// Set top_k (1 to 100)
    pub fn top_k(mut self, top_k: i32) -> Self {
        self.top_k = Some(top_k);
        self
    }

    /// Set top_p (0.1 to 1.0)
    pub fn top_p(mut self, top_p: f64) -> Self {
        self.top_p = Some(top_p);
        self
    }

    /// Set min_p (0.0 to 1.0)
    pub fn min_p(mut self, min_p: f64) -> Self {
        self.min_p = Some(min_p);
        self
    }

    /// Set the number of tokens to predict
    pub fn num_predict(mut self, num_predict: i32) -> Self {
        self.num_predict = Some(num_predict);
        self
    }

    /// Set the context window size
    pub fn num_ctx(mut self, num_ctx: i32) -> Self {
        self.num_ctx = Some(num_ctx);
        self
    }

    /// Set the random seed
    pub fn seed(mut self, seed: i32) -> Self {
        self.seed = Some(seed);
        self
    }

    /// Set stop sequences
    pub fn stop(mut self, stop: Vec<String>) -> Self {
        self.stop = Some(stop);
        self
    }
}

/// Tool function definition for function calling
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolFunction {
    /// Function name
    pub name: String,

    /// Function description
    pub description: String,

    /// Function parameters schema
    pub parameters: serde_json::Value,
}

/// Tool definition for function calling
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tool {
    /// Tool type (currently only "function" is supported)
    #[serde(rename = "type")]
    pub tool_type: String,

    /// Function definition
    pub function: ToolFunction,
}

impl Tool {
    /// Create a new function tool
    pub fn function(name: String, description: String, parameters: serde_json::Value) -> Self {
        Self {
            tool_type: "function".to_string(),
            function: ToolFunction { name, description, parameters },
        }
    }
}

/// Tool call made by the model
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ToolCall {
    /// Tool call ID (optional - some models don't provide this)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,

    /// Tool type (optional - defaults to "function")
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub tool_type: Option<String>,

    /// Function call details
    pub function: FunctionCall,
}

/// Function call details
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FunctionCall {
    /// Position of this call among the calls of one message
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<u32>,

    /// Function name
    pub name: String,

    /// Function arguments - can be either a JSON string or object
    #[serde(with = "arguments_serde")]
    pub arguments: Value,
}

/// Custom serialization for arguments field that can be string or object
mod arguments_serde {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use serde_json::Value;

    pub fn serialize<S>(arguments: &Value, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        arguments.serialize(serializer)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Value, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = Value::deserialize(deserializer)?;
        match value {
            Value::String(text) => {
                if text.trim().is_empty() {
                    Ok(Value::String(text))
                } else {
                    match serde_json::from_str(&text) {
                        Ok(parsed) => Ok(parsed),
                        Err(_) => Ok(Value::String(text)),
                    }
                }
            }
            other => Ok(other),
        }
    }
}

/// Whether and how much a thinking model reasons before it answers
///
/// Leave the request's `think` unset to use the model's default. The values that a model supports
/// are in the `thinking` field of its [`ModelInfo`](crate::models::model_info::ModelInfo).
///
/// ```
/// use ollama_rust_sdk::models::common::Think;
///
/// assert_eq!(Think::from(true), Think::Enabled(true));
/// assert_eq!(Think::from("high"), Think::Level("high".to_string()));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
#[non_exhaustive]
pub enum Think {
    /// Turn thinking on or off
    Enabled(bool),
    /// Think at a level that the model defines, such as "low" or "high"
    Level(String),
}

impl From<bool> for Think {
    fn from(enabled: bool) -> Self {
        Self::Enabled(enabled)
    }
}

impl From<&str> for Think {
    fn from(level: &str) -> Self {
        Self::Level(level.to_string())
    }
}

impl From<String> for Think {
    fn from(level: String) -> Self {
        Self::Level(level)
    }
}

/// Usage statistics for API calls
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Usage {
    /// Number of tokens in the prompt
    pub prompt_tokens: u32,

    /// Number of tokens in the completion
    pub completion_tokens: u32,

    /// Total number of tokens
    pub total_tokens: u32,
}

/// Format of the generated output
///
/// ```
/// use ollama_rust_sdk::models::common::ResponseFormat;
/// use serde_json::json;
///
/// let format = ResponseFormat::Schema(json!({
///     "type": "object",
///     "properties": {"capital": {"type": "string"}},
///     "required": ["capital"]
/// }));
/// # assert_eq!(serde_json::to_value(format).unwrap()["type"], "object");
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum ResponseFormat {
    /// Ordinary text, which requests select by sending no format
    #[default]
    Text,
    /// Any JSON value
    Json,
    /// JSON that matches a JSON Schema object
    Schema(Value),
}

impl ResponseFormat {
    /// Whether a request should leave its format out
    ///
    /// The server knows no name for ordinary text and refuses the string "text".
    #[allow(clippy::ref_option)] // serde passes a reference to the field
    pub(crate) fn is_unset(format: &Option<Self>) -> bool {
        matches!(format, None | Some(Self::Text))
    }
}

impl Serialize for ResponseFormat {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Text => serializer.serialize_str("text"),
            Self::Json => serializer.serialize_str("json"),
            Self::Schema(schema) => schema.serialize(serializer),
        }
    }
}

impl<'de> Deserialize<'de> for ResponseFormat {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match Value::deserialize(deserializer)? {
            Value::String(name) if name == "json" => Ok(Self::Json),
            Value::String(name) if name.is_empty() || name == "text" => Ok(Self::Text),
            schema @ Value::Object(_) => Ok(Self::Schema(schema)),
            _ => {
                Err(serde::de::Error::custom("expected \"text\", \"json\" or a JSON Schema object"))
            }
        }
    }
}

/// How long the server keeps a model loaded after a request
///
/// Leave the request's `keep_alive` unset to use the server's own default.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum KeepAlive {
    /// Keep the model loaded for a duration string such as "5m" or "1h"
    Duration(String),
    /// Keep the model loaded for a number of seconds, where 0 unloads it after the request
    Seconds(u64),
    /// Don't keep the model loaded: unload it as soon as the request is done
    Never,
    /// Keep the model loaded until the server needs the memory or is told to unload it
    Forever,
}

impl Serialize for KeepAlive {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Duration(duration) => serializer.serialize_str(duration),
            Self::Seconds(seconds) => serializer.serialize_u64(*seconds),
            // A null would select the server's default instead of unloading the model.
            Self::Never => serializer.serialize_u64(0),
            // The server reads every negative value as "no expiry".
            Self::Forever => serializer.serialize_i64(-1),
        }
    }
}

impl<'de> Deserialize<'de> for KeepAlive {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Wire {
            Text(String),
            Seconds(u64),
            Number(f64),
        }

        Ok(match Wire::deserialize(deserializer)? {
            Wire::Text(duration) => Self::Duration(duration),
            Wire::Seconds(seconds) => Self::Seconds(seconds),
            Wire::Number(seconds) if seconds < 0.0 => Self::Forever,
            Wire::Number(seconds) => Self::Duration(format!("{seconds}s")),
        })
    }
}

impl Default for KeepAlive {
    fn default() -> Self {
        Self::Duration("5m".to_string())
    }
}

impl From<&str> for KeepAlive {
    fn from(s: &str) -> Self {
        Self::Duration(s.to_string())
    }
}

impl From<u64> for KeepAlive {
    fn from(seconds: u64) -> Self {
        Self::Seconds(seconds)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::chat::ToolChoice;

    #[test]
    fn test_options_builder() {
        let options = Options::new().temperature(0.7).top_k(40).top_p(0.9).num_predict(100);

        assert_eq!(options.temperature, Some(0.7));
        assert_eq!(options.top_k, Some(40));
        assert_eq!(options.top_p, Some(0.9));
        assert_eq!(options.num_predict, Some(100));
    }

    #[test]
    fn test_tool_creation() {
        let tool = Tool::function(
            "get_weather".to_string(),
            "Get weather for a location".to_string(),
            serde_json::json!({
                "type": "object",
                "properties": {
                    "location": {"type": "string"}
                }
            }),
        );

        assert_eq!(tool.tool_type, "function");
        assert_eq!(tool.function.name, "get_weather");
    }

    #[test]
    fn test_keep_alive_variants() {
        let duration = KeepAlive::from("10m");
        let seconds = KeepAlive::from(300u64);

        match duration {
            KeepAlive::Duration(d) => assert_eq!(d, "10m"),
            _ => panic!("Expected Duration variant"),
        }

        match seconds {
            KeepAlive::Seconds(s) => assert_eq!(s, 300),
            _ => panic!("Expected Seconds variant"),
        }
    }

    #[test]
    fn response_formats_round_trip() {
        let schema = serde_json::json!({"type": "array", "items": {"type": "integer"}});
        for (format, wire) in [
            (ResponseFormat::Text, serde_json::json!("text")),
            (ResponseFormat::Json, serde_json::json!("json")),
            (ResponseFormat::Schema(schema.clone()), schema),
        ] {
            assert_eq!(serde_json::to_value(&format).unwrap(), wire);
            assert_eq!(serde_json::from_value::<ResponseFormat>(wire).unwrap(), format);
        }
        assert!(serde_json::from_str::<ResponseFormat>("\"yaml\"").is_err());
    }

    #[test]
    fn requests_send_a_schema_as_an_object_and_leave_text_out() {
        use crate::models::{chat::ChatRequest, generation::GenerateRequest};

        let wire = |format: ResponseFormat| {
            let chat = ChatRequest { format: Some(format.clone()), ..ChatRequest::new("gemma4") };
            let generate = GenerateRequest::new("gemma4", "Hi").format(format);
            let chat = serde_json::to_value(chat).unwrap().get("format").cloned();
            assert_eq!(serde_json::to_value(generate).unwrap().get("format").cloned(), chat);
            chat
        };
        let schema = serde_json::json!({"type": "object"});
        assert_eq!(wire(ResponseFormat::Schema(schema.clone())), Some(schema));
        assert_eq!(wire(ResponseFormat::Json), Some(serde_json::json!("json")));
        assert_eq!(wire(ResponseFormat::Text), None);
    }

    #[test]
    fn keep_alive_uses_the_values_the_server_understands() {
        let cases = [
            (KeepAlive::Duration("10m".to_string()), serde_json::json!("10m")),
            (KeepAlive::Seconds(300), serde_json::json!(300)),
            (KeepAlive::Seconds(0), serde_json::json!(0)),
            (KeepAlive::Forever, serde_json::json!(-1)),
        ];
        for (keep_alive, wire) in cases {
            assert_eq!(serde_json::to_value(&keep_alive).unwrap(), wire);
            assert_eq!(serde_json::from_value::<KeepAlive>(wire).unwrap(), keep_alive);
        }
        assert_eq!(serde_json::to_value(KeepAlive::Never).unwrap(), serde_json::json!(0));

        let from_wire = |wire| serde_json::from_value::<Option<KeepAlive>>(wire).unwrap();
        assert_eq!(from_wire(serde_json::json!(null)), None);
        assert_eq!(from_wire(serde_json::json!(-0.5)), Some(KeepAlive::Forever));
        assert_eq!(
            from_wire(serde_json::json!(1.5)),
            Some(KeepAlive::Duration("1.5s".to_string()))
        );
    }

    #[test]
    fn test_function_call_arguments_deserialization_string() {
        // Test deserialization from JSON string
        let json = r#"{"name": "test_function", "arguments": "{\"param\": \"value\"}"}"#;
        let function_call: FunctionCall = serde_json::from_str(json).unwrap();

        assert_eq!(function_call.name, "test_function");
        assert_eq!(function_call.arguments["param"], "value");
    }

    #[test]
    fn test_function_call_arguments_deserialization_object() {
        // Test deserialization from JSON object
        let json = r#"{"name": "test_function", "arguments": {"param": "value", "number": 42}}"#;
        let function_call: FunctionCall = serde_json::from_str(json).unwrap();

        assert_eq!(function_call.name, "test_function");
        assert_eq!(function_call.arguments["param"], "value");
        assert_eq!(function_call.arguments["number"], 42);
    }

    #[test]
    fn test_function_call_arguments_deserialization_array() {
        // Test deserialization from JSON array
        let json = r#"{"name": "test_function", "arguments": ["arg1", "arg2"]}"#;
        let function_call: FunctionCall = serde_json::from_str(json).unwrap();

        assert_eq!(function_call.name, "test_function");
        assert!(function_call.arguments.is_array());
        assert_eq!(function_call.arguments[0], "arg1");
        assert_eq!(function_call.arguments[1], "arg2");
    }

    #[test]
    fn test_function_call_arguments_serialization() {
        let function_call = FunctionCall {
            index: None,
            name: "test_function".to_string(),
            arguments: serde_json::json!({"param": "value"}),
        };

        let json = serde_json::to_string(&function_call).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["name"], "test_function");
        assert_eq!(parsed["arguments"]["param"], "value");
    }

    #[test]
    fn test_tool_call_with_optional_id() {
        // Test ToolCall without id
        let json = r#"{"function": {"name": "test_func", "arguments": "{\"key\": \"value\"}"}}"#;
        let tool_call: ToolCall = serde_json::from_str(json).unwrap();

        assert!(tool_call.id.is_none());
        assert_eq!(tool_call.function.name, "test_func");
    }

    #[test]
    fn test_tool_call_with_id() {
        // Test ToolCall with id
        let json = r#"{"id": "call_123", "function": {"name": "test_func", "arguments": "{\"key\": \"value\"}"}}"#;
        let tool_call: ToolCall = serde_json::from_str(json).unwrap();

        assert_eq!(tool_call.id, Some("call_123".to_string()));
        assert_eq!(tool_call.function.name, "test_func");
    }

    #[test]
    fn test_tool_call_serialization() {
        let tool_call = ToolCall {
            id: Some("call_456".to_string()),
            tool_type: Some("function".to_string()),
            function: FunctionCall {
                index: None,
                name: "get_weather".to_string(),
                arguments: serde_json::json!({"location": "New York"}),
            },
        };

        let json = serde_json::to_string(&tool_call).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();

        assert_eq!(parsed["id"], "call_456");
        assert_eq!(parsed["function"]["name"], "get_weather");
    }

    #[test]
    fn test_tool_choice_variants() {
        // Test ToolChoice::Auto
        let auto_choice = ToolChoice::Auto("auto".to_string());
        match auto_choice {
            ToolChoice::Auto(s) => assert_eq!(s, "auto"),
            _ => panic!("Expected Auto variant"),
        }

        // Test ToolChoice::None
        let none_choice = ToolChoice::None("none".to_string());
        match none_choice {
            ToolChoice::None(s) => assert_eq!(s, "none"),
            _ => panic!("Expected None variant"),
        }

        // Test ToolChoice::Specific
        let specific_choice = ToolChoice::Specific {
            tool_type: "function".to_string(),
            function: crate::models::chat::FunctionChoice { name: "my_function".to_string() },
        };
        match specific_choice {
            ToolChoice::Specific { tool_type, function } => {
                assert_eq!(tool_type, "function");
                assert_eq!(function.name, "my_function");
            }
            _ => panic!("Expected Specific variant"),
        }
    }

    #[test]
    fn test_tool_choice_serialization() {
        // Test Auto serialization
        let auto_choice = ToolChoice::Auto("auto".to_string());
        let json = serde_json::to_string(&auto_choice).unwrap();
        assert_eq!(json, "\"auto\"");

        // Test None serialization
        let none_choice = ToolChoice::None("none".to_string());
        let json = serde_json::to_string(&none_choice).unwrap();
        assert_eq!(json, "\"none\"");

        // Test Specific serialization
        let specific_choice = ToolChoice::Specific {
            tool_type: "function".to_string(),
            function: crate::models::chat::FunctionChoice { name: "my_function".to_string() },
        };
        let json = serde_json::to_string(&specific_choice).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["type"], "function");
        assert_eq!(parsed["function"]["name"], "my_function");
    }

    #[test]
    fn test_edge_cases_function_arguments() {
        // Test with empty string
        let json = r#"{"name": "test", "arguments": ""}"#;
        let function_call: FunctionCall = serde_json::from_str(json).unwrap();
        assert_eq!(function_call.arguments, Value::String(String::new()));

        // Test with null (should remain null)
        let json = r#"{"name": "test", "arguments": null}"#;
        let function_call: FunctionCall = serde_json::from_str(json).unwrap();
        assert_eq!(function_call.arguments, Value::Null);

        // Test with number (should remain number)
        let json = r#"{"name": "test", "arguments": 42}"#;
        let function_call: FunctionCall = serde_json::from_str(json).unwrap();
        assert_eq!(function_call.arguments, Value::Number(serde_json::Number::from(42)));

        // Test with boolean (should remain boolean)
        let json = r#"{"name": "test", "arguments": true}"#;
        let function_call: FunctionCall = serde_json::from_str(json).unwrap();
        assert_eq!(function_call.arguments, Value::Bool(true));
    }
}
