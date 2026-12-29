//! Ask a decision model several questions about one ticket.
//!
//! `OLLAMA_MODEL` must name a model that supports System One, such as `nimble`.

use ollama_rust_sdk::{
    OllamaClient,
    models::system_one::{Answer, Question, SystemOneRequest},
};
use serde_json::json;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = OllamaClient::from_env()?;
    let ticket = json!({"ticket": "I was charged twice and need this fixed today."});
    let request = SystemOneRequest::new(std::env::var("OLLAMA_MODEL")?, ticket)
        .question("refund", Question::noul("Does the customer ask for money back?"))
        .question(
            "team",
            Question::choice(
                "Which team should answer?",
                [("billing", "Payments and invoices"), ("technical", "Software problems")],
            ),
        )
        .question("urgency", Question::score("How urgent is it?", ["Routine", "Soon", "Now"]));

    let response = client.system_one(&request).await?;
    for (question, answer) in response.answers.iter() {
        match answer {
            Answer::Noul { noul, .. } => println!("{question}: {:.0}% yes", noul * 100.0),
            Answer::Choice { choice, confidence, .. } => {
                println!("{question}: {choice} (confidence {confidence:.2})");
            }
            Answer::Score { score, .. } => println!("{question}: {score:.2}"),
            _ => println!("{question}: {answer:?}"),
        }
    }
    Ok(())
}
