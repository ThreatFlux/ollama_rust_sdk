//! Ask the same question through the OpenAI and Anthropic compatible routes.

use futures_util::StreamExt;
use ollama_rust_sdk::{
    OllamaClient,
    models::{
        anthropic::{InputMessage, MessagesRequest},
        openai::{ChatCompletionMessage, ChatCompletionRequest},
    },
};

const QUESTION: &str = "Why is the sky blue? Answer in one sentence.";

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = OllamaClient::from_env()?;
    let model = std::env::var("OLLAMA_MODEL")?;

    let request = ChatCompletionRequest::new(&model).message(ChatCompletionMessage::user(QUESTION));
    let mut stream = client.openai().chat_completion_stream(request).await?;
    while let Some(chunk) = stream.next().await {
        print!("{}", chunk?.text().unwrap_or_default());
    }
    println!();

    let request = MessagesRequest::new(&model, 1024).message(InputMessage::user(QUESTION));
    let mut stream = client.anthropic().message_stream(request).await?;
    while let Some(event) = stream.next().await {
        print!("{}", event?.text().unwrap_or_default());
    }
    println!();
    Ok(())
}
