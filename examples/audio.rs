//! Transcribe a WAV file, or speak a text into one.
//!
//! ```bash
//! OLLAMA_MODEL=phonon cargo run --example audio -- speak "Hello from Ollama." hello.wav
//! OLLAMA_MODEL=gemma4:e2b cargo run --example audio -- transcribe hello.wav
//! ```

use ollama_rust_sdk::{
    OllamaClient,
    models::audio::{SpeechRequest, TranscriptionRequest},
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = OllamaClient::from_env()?;
    let model = std::env::var("OLLAMA_MODEL")?;
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();

    match arguments.as_slice() {
        ["speak", text, path] => {
            let audio = client.openai().speech(&SpeechRequest::new(model, *text)).await?;
            std::fs::write(path, &audio)?;
            println!("Wrote {} bytes to {path}", audio.len());
        }
        ["transcribe", path] => {
            let request = TranscriptionRequest::new(model, std::fs::read(path)?);
            let transcription = client.openai().transcribe(request).await?;
            for segment in &transcription.segments {
                println!("[{:.1}s to {:.1}s] {}", segment.start, segment.end, segment.text);
            }
        }
        _ => return Err("use `speak <text> <file>` or `transcribe <file>`".into()),
    }
    Ok(())
}
