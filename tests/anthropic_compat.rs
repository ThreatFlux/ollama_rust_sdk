//! The Anthropic-compatible route against payloads shaped as Ollama documents and sends them.

use futures_util::StreamExt;
use ollama_rust_sdk::{
    OllamaClient, OllamaError,
    models::anthropic::{
        BlockDelta, ContentBlock, InputMessage, MessagesEvent, MessagesRequest, Thinking,
    },
};
use serde_json::{Value, json};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_json, header, method, path},
};

async fn server(request: Value, response: ResponseTemplate) -> (MockServer, OllamaClient) {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/messages"))
        .and(header("anthropic-version", "2023-06-01"))
        .and(body_json(request))
        .respond_with(response)
        .expect(1)
        .mount(&server)
        .await;
    let client = OllamaClient::new(server.uri()).unwrap();
    (server, client)
}

fn stream_of(events: &[Value]) -> ResponseTemplate {
    let body: Vec<_> = events
        .iter()
        .map(|event| format!("event: {}\ndata: {event}\n\n", event["type"].as_str().unwrap()))
        .collect();
    ResponseTemplate::new(200).set_body_raw(body.concat(), "text/event-stream")
}

/// Content of a reply that calls a tool, with a block that the SDK doesn't know.
fn reply_content() -> Value {
    json!([
        {"type": "thinking", "thinking": "I need the weather."},
        {"type": "text", "text": "Let me look."},
        {"type": "tool_use", "id": "call_1", "name": "get_weather", "input": {"city": "Oslo"}},
        {"type": "web_search_tool_result", "tool_use_id": "srv_1", "content": []}
    ])
}

#[tokio::test]
async fn a_message_sends_its_controls_and_reads_every_block() {
    let schema = json!({"type": "object", "properties": {"city": {"type": "string"}}});
    let tool = json!({
        "type": "function",
        "function": {"name": "get_weather", "description": "Get it", "parameters": schema}
    });
    let (_server, client) = server(
        json!({
            "model": "gemma4", "max_tokens": 1024, "stream": false, "system": "Be brief.",
            "messages": [{"role": "user", "content": "Weather in Oslo?"}],
            "temperature": 0.5, "top_p": 0.75, "top_k": 40, "stop_sequences": ["END"],
            "tools": [{"name": "get_weather", "description": "Get it", "input_schema": schema}],
            "thinking": {"type": "enabled"}, "output_config": {"effort": "high"},
            "metadata": {"trace": "1"}
        }),
        ResponseTemplate::new(200).set_body_json(json!({
            "id": "msg_1", "type": "message", "role": "assistant", "model": "gemma4",
            "content": reply_content(), "stop_reason": "tool_use",
            "usage": {"input_tokens": 12, "cache_read_input_tokens": 3, "output_tokens": 8}
        })),
    )
    .await;
    let request = MessagesRequest::new("gemma4", 1024)
        .system("Be brief.")
        .message(InputMessage::user("Weather in Oslo?"))
        .temperature(0.5)
        .top_p(0.75)
        .top_k(40)
        .stop_sequence("END")
        .tool(&serde_json::from_value(tool).unwrap())
        .thinking(Thinking::Enabled)
        .effort("high")
        .extra("metadata", json!({"trace": "1"}));
    let reply = client.anthropic().message(request).await.unwrap();
    assert_eq!(reply.text(), "Let me look.");
    assert_eq!(reply.stop_reason.as_deref(), Some("tool_use"));
    assert_eq!(reply.usage.cache_read_input_tokens, Some(3));
    assert!(matches!(
        &reply.content[2],
        ContentBlock::ToolUse { id, input, .. } if id == "call_1" && input["city"] == "Oslo"
    ));
    assert_eq!(serde_json::to_value(&reply.content).unwrap(), reply_content());
}

#[test]
fn a_reply_goes_back_with_tool_results() {
    let reply: Vec<ContentBlock> = serde_json::from_value(reply_content()).unwrap();
    let results = vec![
        ContentBlock::tool_result("call_1", "4 degrees"),
        ContentBlock::tool_error("call_1", vec![ContentBlock::text("offline")]),
        ContentBlock::image_base64("image/png", "iVBO"),
    ];
    let request = MessagesRequest::new("gemma4", 1024)
        .message(InputMessage::assistant(reply))
        .message(InputMessage::user(results));
    assert_eq!(
        serde_json::to_value(request).unwrap()["messages"],
        json!([
            {"role": "assistant", "content": reply_content()},
            {"role": "user", "content": [
                {"type": "tool_result", "tool_use_id": "call_1", "content": "4 degrees"},
                {
                    "type": "tool_result", "tool_use_id": "call_1", "is_error": true,
                    "content": [{"type": "text", "text": "offline"}]
                },
                {"type": "image", "source": {
                    "type": "base64", "media_type": "image/png", "data": "iVBO"
                }}
            ]}
        ])
    );
}

fn message_start() -> Value {
    json!({"type": "message_start", "message": {
        "id": "msg_1", "type": "message", "role": "assistant", "model": "gemma4", "content": [],
        "usage": {"input_tokens": 9, "output_tokens": 0}
    }})
}

#[tokio::test]
async fn a_streamed_message_ends_with_its_stop_event() {
    let (_server, client) = server(
        json!({
            "model": "gemma4", "max_tokens": 16, "stream": true,
            "messages": [{"role": "user", "content": "Hi"}]
        }),
        stream_of(&[
            message_start(),
            json!({"type": "ping"}),
            json!({"type": "content_block_start", "index": 0,
                "content_block": {"type": "thinking", "thinking": ""}}),
            json!({"type": "content_block_delta", "index": 0,
                "delta": {"type": "thinking_delta", "thinking": "Hm."}}),
            json!({"type": "content_block_stop", "index": 0}),
            json!({"type": "content_block_start", "index": 1,
                "content_block": {"type": "text", "text": ""}}),
            json!({"type": "content_block_delta", "index": 1,
                "delta": {"type": "text_delta", "text": "Hello"}}),
            json!({"type": "content_block_delta", "index": 1,
                "delta": {"type": "new_delta", "value": 1}}),
            json!({"type": "content_block_stop", "index": 1}),
            json!({"type": "content_block_start", "index": 2, "content_block":
                {"type": "tool_use", "id": "call_1", "name": "get_weather", "input": {}}}),
            json!({"type": "content_block_delta", "index": 2,
                "delta": {"type": "input_json_delta", "partial_json": "{\"city\":\"Oslo\"}"}}),
            json!({"type": "content_block_stop", "index": 2}),
            json!({"type": "new_event", "value": 1}),
            json!({"type": "message_delta", "delta": {"stop_reason": "tool_use"},
                "usage": {"input_tokens": 9, "output_tokens": 4}}),
            json!({"type": "message_stop"}),
        ]),
    )
    .await;
    let request = MessagesRequest::new("gemma4", 16).message(InputMessage::user("Hi"));
    let stream = client.anthropic().message_stream(request).await.unwrap();
    let events: Vec<_> = stream.map(Result::unwrap).collect().await;
    assert_eq!(events.len(), 15);
    assert_eq!(events.iter().filter_map(MessagesEvent::text).collect::<String>(), "Hello");
    assert!(matches!(
        &events[10],
        MessagesEvent::ContentBlockDelta { delta: BlockDelta::InputJsonDelta { partial_json, .. }, .. }
            if partial_json == "{\"city\":\"Oslo\"}"
    ));
    assert_eq!(events[12], MessagesEvent::Unknown);
    assert!(matches!(
        &events[13],
        MessagesEvent::MessageDelta { delta, usage, .. }
            if delta.stop_reason.as_deref() == Some("tool_use") && usage.output_tokens == 4
    ));
}

#[tokio::test]
async fn a_partial_message_never_passes_for_a_complete_one() {
    let request = json!({"model": "gemma4", "max_tokens": 1, "messages": [], "stream": true});
    let delta = json!({"type": "content_block_delta", "index": 0,
        "delta": {"type": "text_delta", "text": "Hel"}});
    // The marker ends OpenAI streams, not this one.
    for end in ["", "data: [DONE]\n\n"] {
        let body = format!("event: content_block_delta\ndata: {delta}\n\n{end}");
        let response = ResponseTemplate::new(200).set_body_raw(body, "text/event-stream");
        let (_server, client) = server(request.clone(), response).await;
        let stream = client.anthropic().message_stream(MessagesRequest::new("gemma4", 1)).await;
        let events: Vec<_> = stream.unwrap().collect().await;
        assert_eq!(events.len(), 2, "{end}");
        assert_eq!(events[0].as_ref().unwrap().text(), Some("Hel"));
        assert!(matches!(events[1], Err(OllamaError::StreamError(_))));
    }
}

#[tokio::test]
async fn errors_are_reported_before_and_during_a_stream() {
    let error = |message: &str| json!({"type": "error", "error": {"type": "api_error", "message": message}});
    let request = json!({"model": "gemma4", "max_tokens": 1, "messages": [], "stream": true});

    let (_server, client) =
        server(request.clone(), stream_of(&[message_start(), error("runner crashed")])).await;
    let stream = client.anthropic().message_stream(MessagesRequest::new("gemma4", 1)).await;
    let events: Vec<_> = stream.unwrap().collect().await;
    assert_eq!(events.len(), 2);
    assert!(matches!(
        &events[1],
        Err(OllamaError::StreamError(message)) if message == "runner crashed"
    ));

    let (_server, client) =
        server(request, ResponseTemplate::new(404).set_body_json(error("no such model"))).await;
    let refused = client.anthropic().message_stream(MessagesRequest::new("gemma4", 1)).await;
    assert!(matches!(
        refused,
        Err(OllamaError::ServerError { status: 404, message }) if message.contains("no such model")
    ));
}

#[test]
fn a_damaged_block_is_an_error_and_an_unknown_one_is_kept() {
    let read = |block: &Value| serde_json::from_value::<ContentBlock>(block.clone());

    let unknown = json!({"type": "server_tool_use", "id": "srvtoolu_1", "input": {"query": "x"}});
    assert_eq!(read(&unknown).unwrap(), ContentBlock::Other(unknown.clone()));
    assert_eq!(serde_json::to_value(read(&unknown).unwrap()).unwrap(), unknown);
    let text = read(&json!({"type": "text", "text": "Hi", "citations": null})).unwrap();
    assert_eq!(text, ContentBlock::text("Hi"));

    for damaged in [
        json!({"type": "tool_use", "name": "f", "input": {"a": 1}}),
        json!({"type": "text", "text": 1}),
        json!({"text": "Hi"}),
        json!("Hi"),
    ] {
        assert!(read(&damaged).is_err(), "{damaged}");
    }
}
