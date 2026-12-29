//! Streams must decode the same way however the network divides them into chunks.

use futures_util::{Stream, StreamExt};
use ollama_rust_sdk::{ClientConfig, OllamaClient, OllamaError};
use std::{
    io::{Read, Write},
    net::TcpListener,
    thread::JoinHandle,
    time::Duration,
};

const GENERATE: &str = concat!(
    r#"{"model":"gemma4","created_at":"2025-10-26T17:15:24.097767Z","response":"Grüße","done":false}"#,
    "\n",
    r#"{"model":"gemma4","created_at":"2025-10-26T17:15:24.109172Z","response":" 👋","done":false}"#,
    "\n",
    r#"{"model":"gemma4","created_at":"2025-10-26T17:15:24.166576Z","response":"!","done":true,"done_reason":"stop","eval_count":3}"#,
    "\n",
);

const PULL: &str = concat!(
    r#"{"status":"pulling manifest"}"#,
    "\n",
    r#"{"status":"pulling 970aa74c0a90","digest":"sha256:970aa74c0a90","total":274290656,"completed":1024}"#,
    "\n",
    r#"{"status":"success"}"#,
    "\n",
);

/// Serve one request, sending each piece of the body as its own HTTP chunk.
fn serve(pieces: Vec<Vec<u8>>) -> (OllamaClient, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let client = OllamaClient::new(format!("http://{}", listener.local_addr().unwrap())).unwrap();
    let server = std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        socket.set_nodelay(true).unwrap();
        read_request(&mut socket);
        socket
            .write_all(
                b"HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\n\
                  Transfer-Encoding: chunked\r\nConnection: close\r\n\r\n",
            )
            .unwrap();
        for piece in pieces {
            write!(socket, "{:x}\r\n", piece.len()).unwrap();
            socket.write_all(&piece).unwrap();
            socket.write_all(b"\r\n").unwrap();
            socket.flush().unwrap();
            std::thread::sleep(Duration::from_millis(5));
        }
        socket.write_all(b"0\r\n\r\n").unwrap();
    });
    (client, server)
}

fn read_request(socket: &mut impl Read) {
    let mut request = Vec::new();
    let mut buffer = [0; 4096];
    loop {
        let read = socket.read(&mut buffer).unwrap();
        request.extend_from_slice(&buffer[..read]);
        let text = String::from_utf8_lossy(&request);
        let Some((head, body)) = text.split_once("\r\n\r\n") else { continue };
        let length = head
            .lines()
            .find_map(|line| {
                line.to_ascii_lowercase()
                    .strip_prefix("content-length:")
                    .map(|value| value.trim().parse::<usize>().unwrap())
            })
            .unwrap_or(0);
        if body.len() >= length {
            return;
        }
    }
}

/// One chunk for the whole body, and chunks that split records and characters.
fn divisions(body: &str) -> Vec<Vec<Vec<u8>>> {
    let bytes = body.as_bytes();
    [bytes.len(), 50, 7]
        .into_iter()
        .map(|size| bytes.chunks(size).map(<[u8]>::to_vec).collect())
        .collect()
}

async fn collect<T>(stream: impl Stream<Item = ollama_rust_sdk::Result<T>>) -> Vec<T> {
    stream.map(Result::unwrap).collect().await
}

#[tokio::test]
async fn generate_streams_survive_any_chunking() {
    for pieces in divisions(GENERATE) {
        let (client, server) = serve(pieces);
        let stream = client.generate().model("gemma4").prompt("Hi").stream().await.unwrap();
        let text: Vec<_> = collect(stream).await.into_iter().map(|chunk| chunk.response).collect();
        assert_eq!(text, ["Grüße", " 👋", "!"]);
        server.join().unwrap();
    }
}

#[tokio::test]
async fn chat_streams_survive_any_chunking() {
    let body = GENERATE
        .replace(r#""response":"#, r#""message":{"role":"assistant","content":"#)
        .replace(r#","done":"#, r#"},"done":"#);
    for pieces in divisions(&body) {
        let (client, server) = serve(pieces);
        let stream = client.chat().model("gemma4").add_user_message("Hi").stream().await.unwrap();
        let response = stream.collect_response().await.unwrap();
        assert_eq!(response.message.content, "Grüße 👋!");
        assert_eq!(response.eval_count, Some(3));
        server.join().unwrap();
    }
}

#[tokio::test]
async fn pull_progress_survives_any_chunking() {
    for pieces in divisions(PULL) {
        let (client, server) = serve(pieces);
        let records = collect(client.pull_model_stream("nomic-embed-text").await.unwrap()).await;
        assert_eq!(records.len(), 3);
        assert_eq!(records[1]["completed"], 1024);
        assert_eq!(records[2]["status"], "success");
        server.join().unwrap();
    }
}

#[tokio::test]
async fn a_stream_closed_before_done_reports_an_error() {
    let cut = GENERATE.lines().next().unwrap().as_bytes().to_vec();
    let (client, server) = serve(vec![cut]);
    let stream = client.generate().model("gemma4").prompt("Hi").stream().await.unwrap();
    let items: Vec<_> = stream.collect().await;
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].as_ref().unwrap().response, "Grüße");
    assert!(matches!(items[1], Err(OllamaError::StreamError(_))));
    server.join().unwrap();
}

#[tokio::test]
async fn an_error_object_in_the_stream_reaches_the_caller() {
    let body = format!(
        "{}\n{}\n",
        GENERATE.lines().next().unwrap(),
        r#"{"error":"an error was encountered while running the model"}"#
    );
    let (client, server) = serve(vec![body.into_bytes()]);
    let stream = client.generate().model("gemma4").prompt("Hi").stream().await.unwrap();
    let error = stream.collect_response().await.unwrap_err();
    assert!(error.to_string().contains("an error was encountered while running the model"));
    server.join().unwrap();
}

#[tokio::test]
async fn a_deadline_that_passes_while_a_body_arrives_is_a_timeout() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let config = ClientConfig::builder()
        .base_url(format!("http://{}", listener.local_addr().unwrap()))
        .timeout(Duration::from_millis(300))
        .build()
        .unwrap();
    // Send the headers and the start of a body, and then nothing more.
    std::thread::spawn(move || {
        let mut open = Vec::new();
        for connection in listener.incoming() {
            let mut connection = connection.unwrap();
            // A request in these tests fits one read.
            assert_ne!(connection.read(&mut [0; 4096]).unwrap(), 0);
            write!(connection, "HTTP/1.1 200 OK\r\nContent-Length: 1000\r\n\r\n").unwrap();
            writeln!(connection, r#"{{"status":"pulling"}}"#).unwrap();
            open.push(connection);
        }
    });

    let client = OllamaClient::with_config(config).unwrap();
    let mut stream = client.pull_model_stream("llama3").await.unwrap();
    assert_eq!(stream.next().await.unwrap().unwrap()["status"], "pulling");
    assert!(matches!(stream.next().await, Some(Err(OllamaError::Timeout))));
    assert!(stream.next().await.is_none());
    assert!(matches!(client.pull_model("llama3").await, Err(OllamaError::Timeout)));
    assert!(matches!(client.list_models().await, Err(OllamaError::Timeout)));
    assert!(matches!(client.version().await, Err(OllamaError::Timeout)));
}
