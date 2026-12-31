//! Decision requests and answers against payloads shaped as Ollama documents them.

use ollama_rust_sdk::{
    KeepAlive, OllamaClient, OllamaError,
    models::system_one::{Answer, Question, SystemOneRequest},
};
use serde_json::json;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_string, method, path},
};

async fn server(request: &str, response: ResponseTemplate) -> (MockServer, OllamaClient) {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/systemone"))
        // The order of questions and options matters, so compare the exact text.
        .and(body_string(request))
        .respond_with(response)
        .expect(1)
        .mount(&server)
        .await;
    let client = OllamaClient::new(server.uri()).unwrap();
    (server, client)
}

/// Request with every question type, in an order that is not alphabetical.
const QUESTIONS: &str = concat!(
    r#"{"model":"nimble","state":{"ticket":"I was charged twice."},"questions":{"#,
    r#""refund":{"type":"noul","instructions":"Is a refund requested?","#,
    r#""criteria":{"false":"No refund","true":"A refund"}},"#,
    r#""label":{"type":"choice","instructions":"Which label fits?","#,
    r#""criteria":{"technical":"Software problems","billing":"Payments"}},"#,
    r#""bare":{"type":"choice","instructions":"Which one?","criteria":{"b":null,"a":null}},"#,
    r#""urgency":{"type":"score","instructions":"How urgent?","#,
    r#""criteria":["Routine","Soon","Immediate"]}},"keep_alive":"10m"}"#,
);

/// Answers to [`QUESTIONS`].
const ANSWERS: &str = concat!(
    r#"{"model":"nimble","answers":{"#,
    r#""refund":{"type":"noul","noul":0.9989},"#,
    r#""label":{"type":"choice","choice":"billing","#,
    r#""probabilities":{"technical":0.0125,"billing":0.9875},"confidence":0.8906},"#,
    r#""bare":{"type":"choice","choice":"b","probabilities":{"b":0.6,"a":0.4},"confidence":0.03},"#,
    r#""urgency":{"type":"score","score":0.8308,"#,
    r#""legend":{"0":"Routine","1":"Soon","2":"Immediate"},"#,
    r#""probabilities":{"0":0.3,"1":0.57,"2":0.13},"confidence":0.14}},"#,
    r#""usage":{"input_tokens":174,"output_tokens":1},"prompt_eval_cached_count":12}"#,
);

#[tokio::test]
async fn every_question_type_is_asked_and_answered_in_order() {
    let (_server, client) =
        server(QUESTIONS, ResponseTemplate::new(200).set_body_string(ANSWERS)).await;

    let request = SystemOneRequest::new("nimble", json!({"ticket": "I was charged twice."}))
        .question(
            "refund",
            Question::noul_with_criteria("Is a refund requested?", "No refund", "A refund"),
        )
        .question(
            "label",
            Question::choice(
                "Which label fits?",
                [("technical", "Software problems"), ("billing", "Payments")],
            ),
        )
        .question("bare", Question::choice_of_labels("Which one?", ["b", "a"]))
        .question("urgency", Question::score("How urgent?", ["Routine", "Soon", "Immediate"]))
        .keep_alive(KeepAlive::Duration("10m".to_string()));
    let response = client.system_one(&request).await.unwrap();

    let names: Vec<_> = response.answers.iter().map(|(name, _)| name).collect();
    assert_eq!(names, ["refund", "label", "bare", "urgency"]);
    assert_eq!(response.usage.input_tokens, 174);
    assert_eq!(response.prompt_eval_cached_count, Some(12));
    assert!(matches!(
        response.answers.get("refund"),
        Some(Answer::Noul { noul, .. }) if (noul - 0.9989).abs() < 1e-9
    ));
    let Some(Answer::Choice { choice, probabilities, .. }) = response.answers.get("label") else {
        panic!("expected a choice");
    };
    assert_eq!(choice, "billing");
    assert_eq!(probabilities.get("technical"), Some(&0.0125));
    let Some(Answer::Score { score, legend, .. }) = response.answers.get("urgency") else {
        panic!("expected a score");
    };
    assert!((score - 0.8308).abs() < 1e-9);
    assert_eq!(legend.get("2").map(String::as_str), Some("Immediate"));
}

#[tokio::test]
async fn images_are_sent_and_a_refusal_is_reported() {
    let (_server, client) = server(
        concat!(
            r#"{"model":"nimble","state":"A screenshot.","images":["aGk="],"#,
            r#""questions":{"app":{"type":"noul","instructions":"Is this a terminal?"}}}"#
        ),
        ResponseTemplate::new(400)
            .set_body_json(json!({"error": "model \"nimble\" does not support images"})),
    )
    .await;
    let request = SystemOneRequest::new("nimble", "A screenshot.")
        .image("aGk=")
        .question("app", Question::noul("Is this a terminal?"));
    assert!(matches!(
        client.system_one(&request).await,
        Err(OllamaError::ServerError { status: 400, message }) if message.contains("images")
    ));
}
