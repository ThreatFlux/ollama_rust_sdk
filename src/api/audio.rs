//! Audio API implementation, part of the OpenAI-compatible endpoints

use super::openai::OpenAiApi;
use crate::{
    error::Result,
    models::audio::{SpeechRequest, Transcription, TranscriptionEvent, TranscriptionRequest},
    streaming::{
        audio::AudioStream,
        sse::{End, EventStream},
    },
    utils::http::{expect_success, read_json},
};
use reqwest::{
    Response,
    multipart::{Form, Part},
};

impl OpenAiApi {
    /// Turn text into speech
    ///
    /// # Errors
    /// Returns an error if the HTTP request fails or the server returns an error.
    pub async fn speech(&self, request: &SpeechRequest) -> Result<Vec<u8>> {
        let response = expect_success(self.post("v1/audio/speech", request).await?).await?;
        Ok(response.bytes().await?.to_vec())
    }

    /// Turn text into speech, piece by piece
    ///
    /// # Errors
    /// Returns an error if the HTTP request fails or the server returns an error.
    pub async fn speech_stream(&self, request: &SpeechRequest) -> Result<AudioStream> {
        let response = expect_success(self.post("v1/audio/speech", request).await?).await?;
        Ok(AudioStream::new(response))
    }

    /// Transcribe a recording in its own language
    ///
    /// # Errors
    /// Returns an error if the HTTP request fails or the server returns an error.
    pub async fn transcribe(&self, request: TranscriptionRequest) -> Result<Transcription> {
        let form = form(request)?.text("response_format", "verbose_json");
        read_json(self.upload("v1/audio/transcriptions", form).await?).await
    }

    /// Transcribe a recording in its own language, piece by piece
    ///
    /// # Errors
    /// Returns an error if the HTTP request fails or the server returns an error.
    pub async fn transcribe_stream(
        &self,
        request: TranscriptionRequest,
    ) -> Result<EventStream<TranscriptionEvent>> {
        self.stream_text("v1/audio/transcriptions", form(request)?).await
    }

    /// Translate a recording into a language, given as a tag such as `en` or an English name
    ///
    /// # Errors
    /// Returns an error if the HTTP request fails or the server returns an error.
    pub async fn translate(
        &self,
        request: TranscriptionRequest,
        to_language: &str,
    ) -> Result<Transcription> {
        let form = form(request)?
            .text("to_language", to_language.to_string())
            .text("response_format", "verbose_json");
        read_json(self.upload("v1/audio/translations", form).await?).await
    }

    /// Translate a recording into a language, piece by piece
    ///
    /// # Errors
    /// Returns an error if the HTTP request fails or the server returns an error.
    pub async fn translate_stream(
        &self,
        request: TranscriptionRequest,
        to_language: &str,
    ) -> Result<EventStream<TranscriptionEvent>> {
        let form = form(request)?.text("to_language", to_language.to_string());
        self.stream_text("v1/audio/translations", form).await
    }

    async fn upload(&self, path: &str, form: Form) -> Result<Response> {
        self.http_client.post(path).multipart(form).send().await
    }

    async fn stream_text(&self, path: &str, form: Form) -> Result<EventStream<TranscriptionEvent>> {
        let response = self.upload(path, form.text("stream", "true")).await?;
        let response = expect_success(response).await?;
        Ok(EventStream::new(
            response.bytes_stream(),
            End::Event(|event| matches!(event, TranscriptionEvent::Done { .. })),
        ))
    }
}

/// Build the fields that transcriptions and translations share.
fn form(request: TranscriptionRequest) -> Result<Form> {
    let audio = Part::bytes(request.audio).file_name("audio.wav").mime_str("audio/wav")?;
    let mut form = Form::new().text("model", request.model).part("file", audio);
    let temperature = request.temperature.map(|temperature| temperature.to_string());
    for (name, value) in
        [("language", request.language), ("prompt", request.prompt), ("temperature", temperature)]
    {
        if let Some(value) = value {
            form = form.text(name, value);
        }
    }
    Ok(form)
}
