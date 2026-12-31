//! Speech, transcription and translation models

use crate::models::openai::null_as_default;
use serde::{Deserialize, Serialize};

/// Request to turn text into speech
///
/// ```
/// use ollama_rust_sdk::models::audio::{SpeechFormat, SpeechRequest};
///
/// let request = SpeechRequest::new("phonon", "Hello from Ollama.").format(SpeechFormat::Pcm);
/// assert_eq!(serde_json::to_value(request).unwrap()["response_format"], "pcm");
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct SpeechRequest {
    /// Model to use
    pub model: String,

    /// Text to speak
    pub input: String,

    /// Voice to use, from the model's [`voices`](crate::models::model_info::ModelInfo::voices)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub voice: Option<String>,

    /// Format of the audio, which is WAV by default
    #[serde(skip_serializing_if = "Option::is_none")]
    pub response_format: Option<SpeechFormat>,
}

impl SpeechRequest {
    /// Speak a text with a model
    pub fn new<M: Into<String>, I: Into<String>>(model: M, input: I) -> Self {
        Self { model: model.into(), input: input.into(), ..Self::default() }
    }

    /// Set the voice, instead of the model's default one
    pub fn voice<S: Into<String>>(mut self, voice: S) -> Self {
        self.voice = Some(voice.into());
        self
    }

    /// Set the format of the audio
    pub const fn format(mut self, format: SpeechFormat) -> Self {
        self.response_format = Some(format);
        self
    }
}

/// Format of generated speech, which is 16-bit mono audio at 24 kHz
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum SpeechFormat {
    /// WAV, whose header leaves the length unknown
    Wav,
    /// Raw little-endian samples
    Pcm,
}

/// Request to transcribe or translate a recording
#[derive(Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct TranscriptionRequest {
    /// Model to use, which must accept audio
    pub model: String,

    /// The recording as a WAV file
    pub audio: Vec<u8>,

    /// Spoken language as a tag or an English name, or none to detect it
    pub language: Option<String>,

    /// Guidance for models that have no instructions of their own for speech
    pub prompt: Option<String>,

    /// Sampling temperature
    pub temperature: Option<f64>,
}

impl TranscriptionRequest {
    /// Transcribe or translate a WAV file with a model
    pub fn new<M: Into<String>, A: Into<Vec<u8>>>(model: M, audio: A) -> Self {
        Self { model: model.into(), audio: audio.into(), ..Self::default() }
    }

    /// Set the spoken language, as a tag such as `fr` or an English name
    pub fn language<S: Into<String>>(mut self, language: S) -> Self {
        self.language = Some(language.into());
        self
    }

    /// Set guidance for models that have no instructions of their own for speech
    pub fn prompt<S: Into<String>>(mut self, prompt: S) -> Self {
        self.prompt = Some(prompt.into());
        self
    }

    /// Set the sampling temperature
    pub const fn temperature(mut self, temperature: f64) -> Self {
        self.temperature = Some(temperature);
        self
    }
}

impl std::fmt::Debug for TranscriptionRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TranscriptionRequest")
            .field("model", &self.model)
            .field("audio", &format_args!("{} bytes", self.audio.len()))
            .field("language", &self.language)
            .field("prompt", &self.prompt)
            .field("temperature", &self.temperature)
            .finish()
    }
}

/// Text of a recording
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Transcription {
    /// The text of all parts
    ///
    /// The server limits the text of a part by its length in seconds, and doesn't say when it cut
    /// one short.
    pub text: String,

    /// English name of the text's language, if the request named one or asked for a translation
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,

    /// Length of the recording in seconds
    pub duration: f64,

    /// Text of each part that the server split the recording into
    #[serde(default, deserialize_with = "null_as_default")]
    pub segments: Vec<TranscriptionSegment>,
}

/// Text of one part of a recording
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct TranscriptionSegment {
    /// Position of the part
    pub id: u32,

    /// Where the part starts, in seconds
    pub start: f64,

    /// Where the part ends, in seconds
    pub end: f64,

    /// Text of the part
    pub text: String,
}

/// Event of a streamed transcription or translation
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum TranscriptionEvent {
    /// More text
    #[serde(rename = "transcript.text.delta")]
    #[non_exhaustive]
    Delta {
        /// The new text
        delta: String,
    },
    /// The end of the stream
    #[serde(rename = "transcript.text.done")]
    #[non_exhaustive]
    Done {
        /// The whole text
        text: String,
    },
    /// An event that this version doesn't know
    #[serde(other)]
    Unknown,
}
