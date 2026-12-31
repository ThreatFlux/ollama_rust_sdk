//! Transcribe a recording, or speak a text into a new WAV file.
//!
//! ```bash
//! OLLAMA_MODEL=gemma4:e2b AUDIO_FILE=recording.wav cargo run --example audio
//! OLLAMA_MODEL=phonon SPEECH_TEXT="Hello from Ollama." SPEECH_FILE=hello.wav cargo run --example audio
//! ```
//!
//! `AUDIO_FILE` is only ever read, and it decides: while it is set, nothing is spoken. `SPEECH_FILE`
//! must not exist yet.

use ollama_rust_sdk::{
    OllamaClient,
    models::audio::{SpeechRequest, TranscriptionRequest},
};
use std::{fs::File, io::Write, path::Path};

type Error = Box<dyn std::error::Error>;

#[derive(Debug, PartialEq)]
enum Task {
    Transcribe { recording: String },
    Speak { text: String, output: String },
}

impl Task {
    /// Choose the task from the variables that `variable` looks up.
    fn choose(variable: impl Fn(&str) -> Option<String>) -> Result<Self, Error> {
        if let Some(recording) = variable("AUDIO_FILE") {
            return Ok(Self::Transcribe { recording });
        }
        match (variable("SPEECH_TEXT"), variable("SPEECH_FILE")) {
            (Some(text), Some(output)) => Ok(Self::Speak { text, output }),
            _ => {
                Err("set AUDIO_FILE to transcribe, or SPEECH_TEXT and SPEECH_FILE to speak".into())
            }
        }
    }
}

/// Write a file that must not exist yet.
fn save(path: &str, audio: &[u8]) -> std::io::Result<()> {
    File::create_new(path)?.write_all(audio)
}

#[tokio::main]
async fn main() -> Result<(), Error> {
    let client = OllamaClient::from_env()?;
    let model = std::env::var("OLLAMA_MODEL")?;

    match Task::choose(|name| std::env::var(name).ok())? {
        Task::Transcribe { recording } => {
            let request = TranscriptionRequest::new(model, std::fs::read(recording)?);
            let transcription = client.openai().transcribe(request).await?;
            for segment in &transcription.segments {
                println!("[{:.1}s to {:.1}s] {}", segment.start, segment.end, segment.text);
            }
        }
        Task::Speak { text, output } => {
            // Find out before the model does its work. `save` checks again when it writes.
            if Path::new(&output).exists() {
                return Err(format!("{output} exists already").into());
            }
            let audio = client.openai().speech(&SpeechRequest::new(model, text)).await?;
            save(&output, &audio)?;
            println!("Wrote {} bytes to {output}", audio.len());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choose(variables: &[(&str, &str)]) -> Result<Task, Error> {
        Task::choose(|name| {
            variables.iter().find(|(key, _)| *key == name).map(|(_, value)| value.to_string())
        })
    }

    #[test]
    fn a_recording_is_transcribed_whatever_else_is_set() {
        let speech = [("SPEECH_TEXT", "Hello"), ("SPEECH_FILE", "hello.wav")];
        let transcribe = Task::Transcribe { recording: "recording.wav".to_string() };
        for others in [&speech[..0], &speech[..1], &speech[..]] {
            let variables = [&[("AUDIO_FILE", "recording.wav")], others].concat();
            assert_eq!(choose(&variables).unwrap(), transcribe, "{others:?}");
        }
    }

    #[test]
    fn speech_needs_a_text_and_a_destination() {
        let speech = [("SPEECH_TEXT", "Hello"), ("SPEECH_FILE", "hello.wav")];
        let speak = Task::Speak { text: "Hello".to_string(), output: "hello.wav".to_string() };
        assert_eq!(choose(&speech).unwrap(), speak);
        for incomplete in [&speech[..0], &speech[..1], &speech[1..]] {
            assert!(choose(incomplete).is_err(), "{incomplete:?}");
        }
    }

    #[test]
    fn an_existing_file_is_not_overwritten() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("hello.wav");
        let name = path.to_str().unwrap();
        save(name, b"first").unwrap();
        let second = save(name, b"second").unwrap_err();
        assert_eq!(second.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(&path).unwrap(), b"first");
    }
}
