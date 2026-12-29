//! Stream what a model thinks apart from what it answers.
//!
//! `OLLAMA_MODEL` must name a model with the `thinking` capability.

use futures_util::StreamExt;
use ollama_rust_sdk::OllamaClient;
use std::io::Write;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = OllamaClient::from_env()?;
    let model = std::env::var("OLLAMA_MODEL")?;

    let info = client.show_model(&model).await?;
    if !info.has_capability("thinking") {
        return Err(format!("{model} does not think").into());
    }

    let mut stream = client
        .chat()
        .model(model)
        .add_user_message("How many times does the letter r appear in strawberry?")
        .think(true)
        .stream()
        .await?;

    let mut answering = false;
    print!("Thinking: ");
    while let Some(chunk) = stream.next().await {
        let message = chunk?.message;
        if let Some(thinking) = message.thinking {
            print!("{thinking}");
        }
        if !message.content.is_empty() {
            if !answering {
                answering = true;
                print!("\n\nAnswer: ");
            }
            print!("{}", message.content);
        }
        std::io::stdout().flush()?;
    }
    println!();
    Ok(())
}
