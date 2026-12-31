//! System One decision request and response models

use crate::models::{common::KeepAlive, ordered::OrderedMap};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Questions for a decision model about one state
///
/// ```
/// use ollama_rust_sdk::models::system_one::{Question, SystemOneRequest};
///
/// let request = SystemOneRequest::new("nimble", "I was charged twice. Please refund me.")
///     .question("refund", Question::noul("Is the customer requesting a refund?"))
///     .question(
///         "team",
///         Question::choice(
///             "Which team should handle this?",
///             [("billing", "Payments and refunds"), ("technical", "Software problems")],
///         ),
///     );
/// assert_eq!(request.questions.len(), 2);
/// ```
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct SystemOneRequest {
    /// Decision model to use
    pub model: String,

    /// What the questions are about: text, or a JSON object or array
    pub state: Value,

    /// Base64-encoded images that all questions share, for models that can see
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<String>,

    /// Named questions, answered in this order
    pub questions: OrderedMap<Question>,

    /// How long to keep the model loaded
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keep_alive: Option<KeepAlive>,
}

impl SystemOneRequest {
    /// Ask a model about a state
    pub fn new<M: Into<String>, S: Into<Value>>(model: M, state: S) -> Self {
        Self { model: model.into(), state: state.into(), ..Self::default() }
    }

    /// Add a question under a name, which its answer will have too
    pub fn question<N: Into<String>>(mut self, name: N, question: Question) -> Self {
        self.questions.insert(name, question);
        self
    }

    /// Add a base64-encoded image
    pub fn image<S: Into<String>>(mut self, image: S) -> Self {
        self.images.push(image.into());
        self
    }

    /// Set how long to keep the model loaded
    pub fn keep_alive(mut self, keep_alive: KeepAlive) -> Self {
        self.keep_alive = Some(keep_alive);
        self
    }
}

/// A question for a decision model
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
#[non_exhaustive]
pub enum Question {
    /// How likely a statement is to be true
    #[non_exhaustive]
    Noul {
        /// The question, as text or JSON
        instructions: Value,
        /// What the two outcomes mean
        #[serde(skip_serializing_if = "Option::is_none")]
        criteria: Option<NoulCriteria>,
    },
    /// Which of the named options fits best
    #[non_exhaustive]
    Choice {
        /// The question, as text or JSON
        instructions: Value,
        /// Options and their descriptions, or `None` for an option that needs none
        criteria: OrderedMap<Option<String>>,
    },
    /// Where on an ordered scale the state falls
    #[non_exhaustive]
    Score {
        /// The question, as text or JSON
        instructions: Value,
        /// Descriptions of the levels, from the lowest to the highest
        criteria: Vec<String>,
    },
}

/// What the two outcomes of a yes-or-no question mean
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoulCriteria {
    /// What a probability near 0 means
    #[serde(rename = "false", skip_serializing_if = "Option::is_none")]
    pub when_false: Option<String>,

    /// What a probability near 1 means
    #[serde(rename = "true", skip_serializing_if = "Option::is_none")]
    pub when_true: Option<String>,
}

impl Question {
    /// Ask how likely a statement is to be true
    pub fn noul<I: Into<Value>>(instructions: I) -> Self {
        Self::Noul { instructions: instructions.into(), criteria: None }
    }

    /// Ask how likely a statement is to be true, describing both outcomes
    pub fn noul_with_criteria<I, F, T>(instructions: I, when_false: F, when_true: T) -> Self
    where
        I: Into<Value>,
        F: Into<String>,
        T: Into<String>,
    {
        Self::Noul {
            instructions: instructions.into(),
            criteria: Some(NoulCriteria {
                when_false: Some(when_false.into()),
                when_true: Some(when_true.into()),
            }),
        }
    }

    /// Ask which of the described options fits best
    pub fn choice<I, C, N, D>(instructions: I, options: C) -> Self
    where
        I: Into<Value>,
        C: IntoIterator<Item = (N, D)>,
        N: Into<String>,
        D: Into<String>,
    {
        let options = options.into_iter().map(|(name, text)| (name, Some(text.into())));
        Self::Choice { instructions: instructions.into(), criteria: options.collect() }
    }

    /// Ask which of the options fits best when their names say enough
    pub fn choice_of_labels<I, C, N>(instructions: I, labels: C) -> Self
    where
        I: Into<Value>,
        C: IntoIterator<Item = N>,
        N: Into<String>,
    {
        let labels = labels.into_iter().map(|name| (name, None));
        Self::Choice { instructions: instructions.into(), criteria: labels.collect() }
    }

    /// Ask for a score on a scale, whose levels go from the lowest to the highest
    pub fn score<I, C, D>(instructions: I, levels: C) -> Self
    where
        I: Into<Value>,
        C: IntoIterator<Item = D>,
        D: Into<String>,
    {
        Self::Score {
            instructions: instructions.into(),
            criteria: levels.into_iter().map(Into::into).collect(),
        }
    }
}

/// Answers of a decision model
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct SystemOneResponse {
    /// Model name from the request
    pub model: String,

    /// Answers under the names of their questions, in the order of the request
    pub answers: OrderedMap<Answer>,

    /// Tokens used to answer
    pub usage: SystemOneUsage,

    /// Prompt tokens read from the cache
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt_eval_cached_count: Option<u64>,
}

/// Answer to a [`Question`]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
#[non_exhaustive]
pub enum Answer {
    /// Answer to a [`Question::Noul`]
    #[non_exhaustive]
    Noul {
        /// Probability that the statement is true, from 0 to 1
        noul: f64,
    },
    /// Answer to a [`Question::Choice`]
    #[non_exhaustive]
    Choice {
        /// Most likely option
        choice: String,
        /// Probability of each option
        probabilities: OrderedMap<f64>,
        /// How strongly the model favors one option, from 0 to 1; not how likely it is correct
        confidence: f64,
    },
    /// Answer to a [`Question::Score`]
    #[non_exhaustive]
    Score {
        /// Average of the zero-based levels, weighted by their probabilities
        score: f64,
        /// Level descriptions under their zero-based index
        #[serde(default)]
        legend: OrderedMap<String>,
        /// Probability of each level under its zero-based index
        probabilities: OrderedMap<f64>,
        /// How strongly the model favors one level, from 0 to 1; not how likely it is correct
        confidence: f64,
    },
}

/// Tokens used to answer decision questions
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct SystemOneUsage {
    /// Input tokens evaluated, counted again when questions are scored separately
    pub input_tokens: u64,

    /// Tokens generated while scoring
    pub output_tokens: u64,
}
