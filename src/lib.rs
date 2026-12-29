//! # Ollama Rust SDK
//!
//! An async, type-safe Rust client for the Ollama API.
//!
//! This community-maintained crate provides builder-based generation and chat,
//! typed streaming, embeddings, server, model, and blob operations, hosted web
//! search, decisions, audio, and Ollama's OpenAI and Anthropic compatible routes.
//! It is not affiliated with, endorsed by, or maintained by Ollama.
//!
//! ## Features
//!
//! - Async/await support with tokio
//! - Type-safe API with proper error handling
//! - Streaming support for real-time text generation
//! - Builder pattern for easy request configuration
//! - Thinking, output that matches a JSON schema, and tool calls
//! - Model listing, inspection, pull, push, create, copy, delete, and running-state operations
//! - Embedding generation with batch processing
//!
//! For the exact implemented surface and known limitations, see the
//! [API coverage matrix](https://github.com/ThreatFlux/ollama_rust_sdk/blob/main/docs/api-coverage.md).
//!
//! ## Quick Start
//!
//! ```rust,no_run
//! use ollama_rust_sdk::OllamaClient;
//!
//! #[tokio::main]
//! async fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let client = OllamaClient::from_env()?;
//!     let model = std::env::var("OLLAMA_MODEL")?;
//!
//!     let response = client
//!         .generate()
//!         .model(model)
//!         .prompt("Why is the sky blue?")
//!         .send()
//!         .await?;
//!
//!     println!("Response: {}", response.response);
//!     Ok(())
//! }
//! ```

pub mod api;
pub mod builders;
pub mod client;
pub mod config;
pub mod error;
pub mod models;
pub mod streaming;
pub mod types;
pub mod utils;

// Re-export main types for convenience
pub use client::OllamaClient;
pub use config::{ClientConfig, ClientConfigBuilder, OLLAMA_CLOUD_URL};
pub use error::{OllamaError, Result};
/// UTC API timestamp with RFC 3339 JSON serialization.
pub use jiff::Timestamp;

// Re-export commonly used types
pub use models::{
    chat::{ChatMessage, ChatRequest, ChatResponse, MessageRole},
    common::{KeepAlive, Options, ResponseFormat, Think, Tool, ToolCall, ToolFunction},
    create::CreateModelRequest,
    embedding::{EmbedRequest, EmbedResponse},
    generation::{GenerateRequest, GenerateResponse},
    logprobs::{Logprob, TokenLogprob},
    model_info::{ModelDetails, ModelInfo, ModelList},
    web::{WebFetchResponse, WebSearchRequest, WebSearchResponse, WebSearchResult},
};

// Re-export builders
pub use builders::{chat_builder::ChatBuilder, generate_builder::GenerateBuilder};

// Re-export streaming types
pub use streaming::{
    audio::AudioStream,
    progress::{ProgressStream, ProgressUpdate},
    sse::EventStream,
    stream::{ChatStream, GenerateStream, StreamChunk},
};
