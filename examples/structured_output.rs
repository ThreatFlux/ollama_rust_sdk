//! Get a reply that matches a JSON schema and read it into a type.

use ollama_rust_sdk::{OllamaClient, ResponseFormat};
use serde::Deserialize;
use serde_json::json;

#[derive(Debug, Deserialize)]
struct Country {
    name: String,
    capital: String,
    languages: Vec<String>,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = OllamaClient::from_env()?;
    let schema = json!({
        "type": "object",
        "properties": {
            "name": {"type": "string"},
            "capital": {"type": "string"},
            "languages": {"type": "array", "items": {"type": "string"}}
        },
        "required": ["name", "capital", "languages"]
    });

    let response = client
        .chat()
        .model(std::env::var("OLLAMA_MODEL")?)
        .add_user_message("Tell me about Canada. Respond in JSON.")
        .format(ResponseFormat::Schema(schema))
        .temperature(0.0)
        .send()
        .await?;

    let country: Country = serde_json::from_str(&response.message.content)?;
    println!("{}: {}, {}", country.name, country.capital, country.languages.join(" and "));
    Ok(())
}
