//! OpenAI-compatible routes against payloads shaped as Ollama documents and sends them.

use futures_util::StreamExt;
use ollama_rust_sdk::{
    OllamaClient, OllamaError,
    models::{
        anthropic::MessagesResponse,
        common::{KeepAlive, ResponseFormat},
        openai::{
            ChatCompletion, ChatCompletionChunk, ChatCompletionMessage, ChatCompletionRequest,
            Completion, CompletionRequest, ContentPart, EmbeddingsRequest,
        },
        responses::{ResponsesInputItem, ResponsesRequest, ResponsesResponse},
    },
};
use serde_json::{Value, json};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_json, method, path},
};

async fn post(endpoint: &str, request: Value, response: ResponseTemplate) -> Server {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(endpoint))
        .and(body_json(request))
        .respond_with(response)
        .expect(1)
        .mount(&server)
        .await;
    Server { client: OllamaClient::new(server.uri()).unwrap(), _server: server }
}

struct Server {
    client: OllamaClient,
    _server: MockServer,
}

fn events(body: impl Into<String>) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_raw(body.into(), "text/event-stream")
}

fn weather_tool() -> ollama_rust_sdk::models::common::Tool {
    serde_json::from_value(json!({
        "type": "function",
        "function": {
            "name": "get_weather",
            "description": "Get the weather",
            "parameters": {"type": "object", "properties": {"city": {"type": "string"}}}
        }
    }))
    .unwrap()
}

/// Message in which the model calls the weather tool.
fn tool_call_message() -> Value {
    json!({
        "role": "assistant",
        "content": "",
        "reasoning": "I need the weather.",
        "tool_calls": [{
            "id": "call_1",
            "index": 0,
            "type": "function",
            "function": {"name": "get_weather", "arguments": "{\"city\":\"Oslo\"}"}
        }]
    })
}

fn chat_completion(message: &Value, finish_reason: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({
        "id": "chatcmpl-1", "object": "chat.completion", "created": 1_798_000_000,
        "model": "gemma4", "system_fingerprint": "fp_ollama",
        "choices": [{"index": 0, "message": message, "finish_reason": finish_reason}],
        "usage": {
            "prompt_tokens": 20, "completion_tokens": 9, "total_tokens": 29,
            "prompt_tokens_details": {"cached_tokens": 4}
        }
    }))
}

#[tokio::test]
async fn chat_completion_sends_its_controls_and_reads_a_tool_call() {
    let server = post(
        "/v1/chat/completions",
        json!({
            "model": "gemma4",
            "messages": [
                {"role": "system", "content": "Be brief."},
                {"role": "user", "content": "Weather in Oslo?"}
            ],
            "stream": false, "max_completion_tokens": 100, "temperature": 0.5, "top_p": 0.75,
            "frequency_penalty": 0.5, "presence_penalty": 0.25, "reasoning_effort": "low",
            "keep_alive": -1, "store": false,
            "tools": [serde_json::to_value(weather_tool()).unwrap()]
        }),
        chat_completion(&tool_call_message(), "tool_calls"),
    )
    .await;
    let request = ChatCompletionRequest::new("gemma4")
        .message(ChatCompletionMessage::system("Be brief."))
        .message(ChatCompletionMessage::user("Weather in Oslo?"))
        .max_completion_tokens(100)
        .temperature(0.5)
        .top_p(0.75)
        .frequency_penalty(0.5)
        .presence_penalty(0.25)
        .tools(vec![weather_tool()])
        .reasoning_effort("low")
        .keep_alive(KeepAlive::Forever)
        .extra("store", false);
    let completion = server.client.openai().chat_completion(request).await.unwrap();
    assert_eq!(completion.choices[0].finish_reason.as_deref(), Some("tool_calls"));
    let call = &completion.message().unwrap().tool_calls[0];
    let arguments: Value = call.function.parse_arguments().unwrap();
    assert_eq!(arguments, json!({"city": "Oslo"}));
    let usage = completion.usage.unwrap();
    assert_eq!(usage.prompt_tokens_details.unwrap().cached_tokens, 4);
}

#[tokio::test]
async fn a_tool_call_goes_back_with_its_result() {
    let server = post(
        "/v1/chat/completions",
        json!({
            "model": "gemma4",
            "messages": [
                tool_call_message(),
                {"role": "tool", "content": "4 degrees", "tool_call_id": "call_1"}
            ],
            "stream": false
        }),
        chat_completion(&json!({"role": "assistant", "content": "It is 4 degrees."}), "stop"),
    )
    .await;
    let request = ChatCompletionRequest::new("gemma4")
        .message(serde_json::from_value(tool_call_message()).unwrap())
        .message(ChatCompletionMessage::tool("call_1", "4 degrees"));
    let completion = server.client.openai().chat_completion(request).await.unwrap();
    assert_eq!(completion.message().unwrap().text(), Some("It is 4 degrees."));
}

/// Streamed chat completion with reasoning, two pieces of text and the usage.
fn chat_stream() -> String {
    let chunk = |delta: Value, finish: Value| {
        format!(
            "data: {}\n\n",
            json!({
                "id": "chatcmpl-1", "object": "chat.completion.chunk", "created": 1,
                "model": "gemma4", "system_fingerprint": "fp_ollama",
                "choices": [{"index": 0, "delta": delta, "finish_reason": finish}]
            })
        )
    };
    [
        chunk(json!({"role": "assistant", "content": "", "reasoning": "Hm."}), Value::Null),
        chunk(json!({"role": "assistant", "content": "Hel"}), Value::Null),
        chunk(json!({"content": "lo"}), json!("stop")),
        "data: {\"id\":\"chatcmpl-1\",\"object\":\"chat.completion.chunk\",\"created\":1,\
         \"model\":\"gemma4\",\"choices\":[],\"usage\":{\"prompt_tokens\":3,\
         \"completion_tokens\":2,\"total_tokens\":5}}\n\n"
            .to_string(),
        "data: [DONE]\n\n".to_string(),
    ]
    .concat()
}

#[tokio::test]
async fn chat_completion_streams_text_and_usage() {
    let server = post(
        "/v1/chat/completions",
        json!({
            "model": "gemma4",
            "messages": [{"role": "user", "content": [
                {"type": "text", "text": "Describe this."},
                {"type": "image_url", "image_url": {"url": "data:image/png;base64,iVBO"}},
                {"type": "input_audio", "input_audio": {"data": "UklG"}}
            ]}],
            "stream": true,
            "stream_options": {"include_usage": true},
            "response_format": {
                "type": "json_schema", "json_schema": {"schema": {"type": "object"}}
            }
        }),
        events(chat_stream()),
    )
    .await;
    let message = ChatCompletionMessage::new(
        ollama_rust_sdk::models::chat::MessageRole::User,
        vec![
            ContentPart::text("Describe this."),
            ContentPart::image_base64("image/png", "iVBO"),
            ContentPart::audio_base64("UklG"),
        ],
    );
    let request = ChatCompletionRequest::new("gemma4")
        .message(message)
        .include_usage()
        .response_format(ResponseFormat::Schema(json!({"type": "object"})));
    let stream = server.client.openai().chat_completion_stream(request).await.unwrap();
    let chunks: Vec<_> = stream.map(Result::unwrap).collect().await;
    assert_eq!(chunks.len(), 4);
    assert_eq!(chunks[0].choices[0].delta.reasoning.as_deref(), Some("Hm."));
    assert_eq!(chunks.iter().filter_map(|chunk| chunk.text()).collect::<String>(), "Hello");
    assert_eq!(chunks[3].usage.as_ref().unwrap().total_tokens, 5);
}

#[tokio::test]
async fn text_completion_works_whole_and_streamed() {
    let reply = json!({
        "id": "cmpl-1", "object": "text_completion", "created": 1, "model": "qwen",
        "system_fingerprint": "fp_ollama",
        "choices": [{"text": "return a + b", "index": 0, "finish_reason": "stop"}],
        "usage": {"prompt_tokens": 5, "completion_tokens": 4, "total_tokens": 9}
    });
    let request = CompletionRequest::new("qwen", "def add(a, b):")
        .suffix("\n")
        .max_tokens(16)
        .seed(7)
        .stop("\n\n");
    let mut body = json!({
        "model": "qwen", "prompt": "def add(a, b):", "suffix": "\n", "max_tokens": 16,
        "seed": 7, "stop": ["\n\n"], "stream": false
    });

    let server =
        post("/v1/completions", body.clone(), ResponseTemplate::new(200).set_body_json(&reply))
            .await;
    let completion = server.client.openai().completion(request.clone()).await.unwrap();
    assert_eq!(completion.text(), Some("return a + b"));

    body["stream"] = json!(true);
    let server =
        post("/v1/completions", body, events(format!("data: {reply}\n\ndata: [DONE]\n\n"))).await;
    let stream = server.client.openai().completion_stream(request).await.unwrap();
    let pieces: Vec<_> = stream.map(Result::unwrap).collect().await;
    assert_eq!(pieces, [completion]);
}

#[tokio::test]
async fn embeddings_keep_the_order_of_the_input() {
    let server = post(
        "/v1/embeddings",
        json!({"model": "embeddinggemma", "input": ["a", "b"], "dimensions": 2}),
        ResponseTemplate::new(200).set_body_json(json!({
            "object": "list",
            "data": [
                {"object": "embedding", "embedding": [0.5, 0.25], "index": 0},
                {"object": "embedding", "embedding": [1, 0], "index": 1}
            ],
            "model": "embeddinggemma",
            "usage": {"prompt_tokens": 4, "total_tokens": 4}
        })),
    )
    .await;
    let request = EmbeddingsRequest::new("embeddinggemma", vec!["a".to_string(), "b".to_string()])
        .dimensions(2);
    let list = server.client.openai().embeddings(&request).await.unwrap();
    assert_eq!(list.data[1].embedding, [1.0, 0.0]);
    assert_eq!(list.usage.prompt_tokens, 4);
}

#[tokio::test]
async fn models_are_listed_and_looked_up() {
    let server = MockServer::start().await;
    let model = json!({"id": "a/b:1", "object": "model", "created": 7, "owned_by": "a"});
    for (route, body) in [
        ("/v1/models", json!({"object": "list", "data": [model]})),
        ("/v1/models/a%2Fb:1", model.clone()),
    ] {
        Mock::given(method("GET"))
            .and(path(route))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .mount(&server)
            .await;
    }
    let openai = OllamaClient::new(server.uri()).unwrap().openai();
    assert_eq!(openai.models().await.unwrap().data[0].id, "a/b:1");
    assert_eq!(openai.model("a/b:1").await.unwrap().owned_by, "a");
    let Err(OllamaError::ServerError { status, .. }) = openai.model("missing").await else {
        panic!("a missing model must be a server error");
    };
    assert_eq!(status, 404);
}

/// Response as Ollama sends it, nulls included.
fn response(status: &str, output: &Value) -> Value {
    json!({
        "id": "resp_1", "object": "response", "created_at": 1, "completed_at": null,
        "status": status, "incomplete_details": null, "model": "gemma4",
        "previous_response_id": null, "instructions": null, "output": output, "error": null,
        "tools": [], "tool_choice": "auto", "truncation": "disabled",
        "parallel_tool_calls": true, "text": {"format": {"type": "text"}}, "top_p": 1,
        "temperature": 1, "reasoning": null, "store": false, "background": false,
        "metadata": {},
        "usage": if status == "completed" {
            json!({
                "input_tokens": 9, "output_tokens": 5, "total_tokens": 14,
                "input_tokens_details": {"cached_tokens": 2},
                "output_tokens_details": {"reasoning_tokens": 0}
            })
        } else {
            Value::Null
        }
    })
}

#[tokio::test]
async fn response_items_go_back_unchanged() {
    let output = json!([
        {
            "id": "rs_1", "type": "reasoning",
            "summary": [{"type": "summary_text", "text": "Check it."}],
            "encrypted_content": "Check it."
        },
        {
            "id": "fc_1", "type": "function_call", "status": "completed", "call_id": "call_1",
            "name": "get_weather", "arguments": "{\"city\":\"Oslo\"}"
        }
    ]);
    let server = post(
        "/v1/responses",
        json!({
            "model": "gemma4",
            "input": "Weather in Oslo?",
            "instructions": "Be brief.",
            "stream": false,
            "think": true,
            "tools": [{
                "type": "function", "name": "get_weather", "description": "Get the weather",
                "parameters": {"type": "object", "properties": {"city": {"type": "string"}}}
            }]
        }),
        ResponseTemplate::new(200).set_body_json(response("completed", &output)),
    )
    .await;
    let request = ResponsesRequest::new("gemma4", "Weather in Oslo?")
        .instructions("Be brief.")
        .think(true)
        .function(&weather_tool());
    let reply = server.client.openai().response(request).await.unwrap();
    assert_eq!(reply.usage.as_ref().unwrap().total_tokens, 14);
    let call = reply.function_calls().next().unwrap();
    assert_eq!(call.parse_arguments::<Value>().unwrap(), json!({"city": "Oslo"}));

    let mut items = vec![ResponsesInputItem::user("Weather in Oslo?")];
    items.push(ResponsesInputItem::function_call_output(call.call_id.as_deref().unwrap(), "4"));
    items.splice(1..1, reply.output.clone().into_iter().map(Into::into));
    let request = ResponsesRequest::new("gemma4", items);
    assert_eq!(
        serde_json::to_value(request).unwrap()["input"],
        json!([
            {"role": "user", "content": "Weather in Oslo?"},
            output[0],
            output[1],
            {"type": "function_call_output", "call_id": "call_1", "output": "4"}
        ])
    );
}

#[tokio::test]
async fn responses_stream_until_their_final_event() {
    let message = json!([{
        "id": "msg_1", "type": "message", "status": "completed", "role": "assistant",
        "content": [
            {"type": "output_text", "text": "Hello", "annotations": [], "logprobs": []}
        ]
    }]);
    let event =
        |data: Value| format!("event: {}\ndata: {data}\n\n", data["type"].as_str().unwrap());
    let body = [
        event(json!({
            "type": "response.created", "sequence_number": 0,
            "response": response("in_progress", &json!([]))
        })),
        event(json!({
            "type": "response.output_text.delta", "sequence_number": 1, "item_id": "msg_1",
            "output_index": 0, "content_index": 0, "delta": "Hello", "logprobs": []
        })),
        event(json!({
            "type": "response.completed", "sequence_number": 2,
            "response": response("completed", &message)
        })),
    ]
    .concat();
    let server = post(
        "/v1/responses",
        json!({
            "model": "gemma4", "input": "Hi", "stream": true,
            "text": {"format": {"type": "json_object"}}
        }),
        events(body),
    )
    .await;
    let request = ResponsesRequest::new("gemma4", "Hi").format(ResponseFormat::Json);
    let stream = server.client.openai().response_stream(request).await.unwrap();
    let events: Vec<_> = stream.map(Result::unwrap).collect().await;
    assert_eq!(events.len(), 3);
    assert_eq!(events[1].output_text_delta(), Some("Hello"));
    assert_eq!(events[1].extra["item_id"], "msg_1");
    assert_eq!(events[2].response.as_ref().unwrap().output_text(), "Hello");
}

#[tokio::test]
async fn a_response_that_did_not_complete_ends_with_an_event_that_says_so() {
    let partial = json!([{
        "id": "msg_1", "type": "message", "status": "incomplete", "role": "assistant",
        "content": [{"type": "output_text", "text": "Hel", "annotations": [], "logprobs": []}]
    }]);
    for (status, field, details, reason) in [
        (
            "failed",
            "error",
            json!({"code": "server_error", "message": "out of memory"}),
            "out of memory",
        ),
        (
            "incomplete",
            "incomplete_details",
            json!({"reason": "max_output_tokens"}),
            "max_output_tokens",
        ),
    ] {
        let mut unfinished = response(status, &partial);
        unfinished[field] = details.clone();
        let delta = json!({"type": "response.output_text.delta", "delta": "Hel"});
        let end = json!({"type": format!("response.{status}"), "response": unfinished});
        let server = post(
            "/v1/responses",
            json!({"model": "gemma4", "input": "Hi", "stream": true}),
            events(format!("data: {delta}\n\ndata: {end}\n\n")),
        )
        .await;
        let request = ResponsesRequest::new("gemma4", "Hi");
        let stream = server.client.openai().response_stream(request).await.unwrap();
        let events: Vec<_> = stream.map(Result::unwrap).collect().await;
        assert_eq!(events.len(), 2);
        assert_eq!(events[1].event_type, format!("response.{status}"));
        let last = events[1].response.as_ref().unwrap();
        assert_eq!((last.status.as_str(), last.output_text().as_str()), (status, "Hel"));
        assert_eq!(serde_json::to_value(last).unwrap()[field], details);
        let Err(OllamaError::StreamError(message)) = events[1].completed() else {
            panic!("a response that is {status} must not count as completed");
        };
        assert!(message.contains(reason), "{message}");
    }
}

#[tokio::test]
async fn a_completed_response_may_be_empty_but_not_missing() {
    let delta = json!({"type": "response.output_text.delta", "delta": "Hel"});
    let empty =
        json!({"type": "response.completed", "response": response("completed", &json!([]))});
    for (end, is_missing) in [(empty, false), (json!({"type": "response.completed"}), true)] {
        let server = post(
            "/v1/responses",
            json!({"model": "gemma4", "input": "Hi", "stream": true}),
            events(format!("data: {delta}\n\ndata: {end}\n\n")),
        )
        .await;
        let request = ResponsesRequest::new("gemma4", "Hi");
        let stream = server.client.openai().response_stream(request).await.unwrap();
        let events: Vec<_> = stream.map(Result::unwrap).collect().await;
        assert!(matches!(events[0].completed(), Err(OllamaError::StreamError(_))));
        match events[1].completed() {
            Ok(response) => assert!(!is_missing && response.output_text().is_empty()),
            Err(error) => assert!(is_missing && matches!(error, OllamaError::InvalidResponse(_))),
        }
    }
}

#[tokio::test]
async fn a_refused_stream_carries_the_servers_message() {
    let error = json!({"error": {
        "message": "model 'nope' not found", "type": "not_found_error", "param": null, "code": null
    }});
    let server = post(
        "/v1/chat/completions",
        json!({"model": "nope", "messages": [], "stream": true}),
        ResponseTemplate::new(404).set_body_json(error),
    )
    .await;
    let refused =
        server.client.openai().chat_completion_stream(ChatCompletionRequest::new("nope")).await;
    assert!(matches!(
        refused,
        Err(OllamaError::ServerError { status: 404, message }) if message.contains("not found")
    ));
}

#[test]
fn a_reply_without_its_list_is_an_error() {
    let reply = json!({
        "id": "1", "created": 1, "created_at": 1, "status": "completed", "model": "gemma4"
    });
    let errors = [
        serde_json::from_value::<ChatCompletion>(reply.clone()).unwrap_err(),
        serde_json::from_value::<ChatCompletionChunk>(reply.clone()).unwrap_err(),
        serde_json::from_value::<Completion>(reply.clone()).unwrap_err(),
        serde_json::from_value::<ResponsesResponse>(reply.clone()).unwrap_err(),
        serde_json::from_value::<MessagesResponse>(reply).unwrap_err(),
    ];
    for (error, field) in errors.iter().zip(["choices", "choices", "choices", "output", "content"])
    {
        assert_eq!(error.to_string(), format!("missing field `{field}`"));
    }
}
