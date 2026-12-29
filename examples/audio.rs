//! Transcribe a WAV file, or speak a text into one.
//!
//! ```bash
//! export AUDIO_FILE=hello.wav
//! OLLAMA_MODEL=phonon SPEECH_TEXT="Hello from Ollama." cargo run --example audio
//! OLLAMA_MODEL=gemma4:e2b cargo run --example audio
//! ```

use ollama_rust_sdk::{
    OllamaClient,
    models::audio::{SpeechRequest, TranscriptionRequest},
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = OllamaClient::from_env()?;
    let model = std::env::var("OLLAMA_MODEL")?;
    let path = std::env::var("AUDIO_FILE")?;

    if let Ok(text) = std::env::var("SPEECH_TEXT") {
        let audio = client.openai().speech(&SpeechRequest::new(model, text)).await?;
        std::fs::write(&path, &audio)?;
        println!("Wrote {} bytes to {path}", audio.len());
    } else {
        let request = TranscriptionRequest::new(model, std::fs::read(&path)?);
        let transcription = client.openai().transcribe(request).await?;
        for segment in &transcription.segments {
            println!("[{:.1}s to {:.1}s] {}", segment.start, segment.end, segment.text);
        }
    }
    Ok(())
}
