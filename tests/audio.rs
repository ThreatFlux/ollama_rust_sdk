//! Audio routes against payloads shaped as Ollama documents them.

use futures_util::StreamExt;
use ollama_rust_sdk::{
    OllamaClient, OllamaError,
    models::audio::{SpeechFormat, SpeechRequest, TranscriptionEvent, TranscriptionRequest},
};
use serde_json::json;
use wiremock::{
    Mock, MockServer, Request, ResponseTemplate,
    matchers::{body_json, method, path},
};

/// Bytes that are no valid UTF-8, to prove that they pass unchanged.
const AUDIO: &[u8] = b"RIFF\xff\xff\xff\xffWAVE\0\r\n--";

async fn serve(endpoint: &str, response: ResponseTemplate) -> (MockServer, OllamaClient) {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(endpoint))
        .respond_with(response)
        .expect(1)
        .mount(&server)
        .await;
    let client = OllamaClient::new(server.uri()).unwrap();
    (server, client)
}

/// Fields of the multipart form that the server received, in order.
async fn form_fields(server: &MockServer) -> Vec<(String, Vec<u8>)> {
    let requests: Vec<Request> = server.received_requests().await.unwrap();
    let content_type = requests[0].headers["content-type"].to_str().unwrap();
    let boundary = content_type.strip_prefix("multipart/form-data; boundary=").unwrap();
    let delimiter = format!("\r\n--{boundary}");
    let body = [b"\r\n", requests[0].body.as_slice()].concat();

    let find = |haystack: &[u8], needle: &[u8]| {
        haystack.windows(needle.len()).position(|window| window == needle)
    };
    let mut rest = &body[delimiter.len()..];
    let mut fields = Vec::new();
    while let Some(end) = find(rest, delimiter.as_bytes()) {
        let split = find(rest, b"\r\n\r\n").unwrap();
        let headers = String::from_utf8(rest[..split].to_vec()).unwrap();
        let name = headers.split("name=\"").nth(1).unwrap().split('"').next().unwrap();
        if name == "file" {
            assert!(headers.contains("filename=\"audio.wav\""), "{headers}");
            assert!(headers.contains("audio/wav"), "{headers}");
        }
        fields.push((name.to_string(), rest[split + 4..end].to_vec()));
        rest = &rest[end + delimiter.len()..];
    }
    fields
}

fn field(name: &str, value: &str) -> (String, Vec<u8>) {
    (name.to_string(), value.as_bytes().to_vec())
}

#[tokio::test]
async fn speech_returns_the_audio_whole_or_in_pieces() {
    let server = MockServer::start().await;
    let request = json!({
        "model": "phonon", "input": "Hello.", "voice": "alba", "response_format": "pcm"
    });
    Mock::given(method("POST"))
        .and(path("/v1/audio/speech"))
        .and(body_json(request))
        .respond_with(ResponseTemplate::new(200).set_body_raw(AUDIO, "audio/pcm"))
        .expect(2)
        .mount(&server)
        .await;
    let openai = OllamaClient::new(server.uri()).unwrap().openai();
    let request = SpeechRequest::new("phonon", "Hello.").voice("alba").format(SpeechFormat::Pcm);

    assert_eq!(openai.speech(&request).await.unwrap(), AUDIO);
    let pieces: Vec<_> =
        openai.speech_stream(&request).await.unwrap().map(Result::unwrap).collect().await;
    assert_eq!(pieces.concat(), AUDIO);
}

#[tokio::test]
async fn a_refused_recording_carries_the_servers_message() {
    let (_server, client) = serve(
        "/v1/audio/transcriptions",
        ResponseTemplate::new(413).set_body_json(json!({"error": {
            "message": "audio uploads are limited to 512 MB",
            "type": "invalid_request_error", "param": null, "code": null
        }})),
    )
    .await;
    let refused = client.openai().transcribe(TranscriptionRequest::new("m", AUDIO)).await;
    assert!(matches!(
        refused,
        Err(OllamaError::ServerError { status: 413, message }) if message.contains("512 MB")
    ));
}

#[tokio::test]
async fn transcription_uploads_a_form_and_reads_segments() {
    let (server, client) = serve(
        "/v1/audio/transcriptions",
        ResponseTemplate::new(200).set_body_json(json!({
            "task": "transcribe", "language": "french", "duration": 1.5, "text": "Bonjour.",
            "segments": [{"id": 0, "start": 0, "end": 1.5, "text": "Bonjour."}]
        })),
    )
    .await;
    let request = TranscriptionRequest::new("gemma4:e2b", AUDIO)
        .language("fr")
        .prompt("A greeting.")
        .temperature(0.5);
    assert!(format!("{request:?}").contains("17 bytes"), "{request:?}");
    let transcription = client.openai().transcribe(request).await.unwrap();
    assert_eq!(transcription.text, "Bonjour.");
    assert_eq!(transcription.language.as_deref(), Some("french"));
    assert!((transcription.segments[0].end - 1.5).abs() < f64::EPSILON);

    assert_eq!(
        form_fields(&server).await,
        [
            field("model", "gemma4:e2b"),
            ("file".to_string(), AUDIO.to_vec()),
            field("language", "fr"),
            field("prompt", "A greeting."),
            field("temperature", "0.5"),
            field("response_format", "verbose_json"),
        ]
    );
}

#[tokio::test]
async fn silence_translates_to_no_segments() {
    let (server, client) = serve(
        "/v1/audio/translations",
        ResponseTemplate::new(200).set_body_json(json!({
            "task": "translate", "language": "spanish", "duration": 2, "text": "", "segments": null
        })),
    )
    .await;
    let request = TranscriptionRequest::new("gemma4:e2b", AUDIO);
    let translation = client.openai().translate(request, "es").await.unwrap();
    assert_eq!(translation.segments, []);
    assert!(form_fields(&server).await.contains(&field("to_language", "es")));
}

#[tokio::test]
async fn streamed_text_ends_with_the_whole_transcript() {
    let body = concat!(
        "data: {\"delta\":\"part1\",\"type\":\"transcript.text.delta\"}\n\n",
        "data: {\"delta\":\" part2\",\"type\":\"transcript.text.delta\"}\n\n",
        "data: {\"text\":\"part1 part2\",\"type\":\"transcript.text.done\"}\n\n",
    );
    let response = || ResponseTemplate::new(200).set_body_raw(body, "text/event-stream");

    let (server, client) = serve("/v1/audio/transcriptions", response()).await;
    let request = TranscriptionRequest::new("gemma4:e2b", AUDIO);
    let stream = client.openai().transcribe_stream(request.clone()).await.unwrap();
    let mut events: Vec<_> = stream.map(Result::unwrap).collect().await;
    assert_eq!(events.len(), 3);
    let Some(TranscriptionEvent::Done { text, .. }) = events.pop() else {
        panic!("the last event must hold the transcript");
    };
    assert_eq!(text, "part1 part2");
    assert!(form_fields(&server).await.contains(&field("stream", "true")));

    let (server, client) = serve("/v1/audio/translations", response()).await;
    let stream = client.openai().translate_stream(request, "en").await.unwrap();
    assert_eq!(stream.count().await, 3);
    assert!(form_fields(&server).await.contains(&field("to_language", "en")));
}

#[tokio::test]
async fn a_partial_transcript_never_passes_for_a_complete_one() {
    // The marker ends other OpenAI streams, not this one.
    for end in ["", "data: [DONE]\n\n"] {
        let body =
            format!("data: {{\"delta\":\"part1\",\"type\":\"transcript.text.delta\"}}\n\n{end}");
        let response = ResponseTemplate::new(200).set_body_raw(body, "text/event-stream");
        let (_server, client) = serve("/v1/audio/transcriptions", response).await;
        let request = TranscriptionRequest::new("gemma4:e2b", AUDIO);
        let events: Vec<_> =
            client.openai().transcribe_stream(request).await.unwrap().collect().await;
        assert_eq!(events.len(), 2, "{end}");
        assert!(events[0].is_ok());
        assert!(matches!(events[1], Err(OllamaError::StreamError(_))));
    }
}

#[tokio::test]
async fn a_stream_that_fails_midway_keeps_its_text_and_reports_why() {
    let body = concat!(
        "data: {\"delta\":\"part1\",\"type\":\"transcript.text.delta\"}\n\n",
        "data: {\"error\":{\"message\":\"runner crashed\",\"type\":\"api_error\",",
        "\"param\":null,\"code\":null}}\n\n",
    );
    let response = ResponseTemplate::new(200).set_body_raw(body, "text/event-stream");
    let (_server, client) = serve("/v1/audio/transcriptions", response).await;
    let request = TranscriptionRequest::new("gemma4:e2b", AUDIO);
    let events: Vec<_> = client.openai().transcribe_stream(request).await.unwrap().collect().await;
    assert!(matches!(&events[0], Ok(TranscriptionEvent::Delta { delta, .. }) if delta == "part1"));
    assert!(matches!(
        &events[1],
        Err(OllamaError::StreamError(message)) if message == "runner crashed"
    ));
    assert_eq!(events.len(), 2);
}
