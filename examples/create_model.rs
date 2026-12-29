//! Create a model with its own system prompt, use it, and delete it again.

use futures_util::StreamExt;
use ollama_rust_sdk::{CreateModelRequest, OllamaClient};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = OllamaClient::from_env()?;
    // A name that no other model has, because this example deletes the model at the end.
    let name = format!("ollama-rust-sdk-example-{}", uuid::Uuid::new_v4().simple());
    let request = CreateModelRequest::new(&name)
        .from_model(std::env::var("OLLAMA_MODEL")?)
        .system("You are a pirate. Answer in one sentence.")
        .parameter("temperature", 0.7);

    let mut progress = client.create_stream(request).await?;
    while let Some(update) = progress.next().await {
        println!("{}", update?.status);
    }

    let response = client.generate().model(&name).prompt("Why is the sea salty?").send().await;
    client.delete_model(&name).await?;
    println!("{}", response?.response);
    Ok(())
}
