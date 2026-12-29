//! Search the web and read the first result through Ollama's hosted API.
//!
//! This contacts ollama.com and needs an API key in `OLLAMA_API_KEY`.

use ollama_rust_sdk::{OllamaClient, WebSearchRequest};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = OllamaClient::cloud_from_env()?;

    let request = WebSearchRequest::new("Rust programming language release notes").max_results(3);
    let results = client.web_search(request).await?.results;
    for result in &results {
        println!("{}\n  {}", result.title, result.url);
    }

    if let Some(first) = results.first() {
        let page = client.web_fetch(&first.url).await?;
        let start: String = page.content.chars().take(500).collect();
        println!("\n{}\n{start}", page.title);
    }
    Ok(())
}
