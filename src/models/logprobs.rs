//! Log probabilities of generated tokens

use serde::{Deserialize, Serialize};

/// A token that the model considered at one position
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct TokenLogprob {
    /// Text of the token
    pub token: String,

    /// Log probability of the token
    pub logprob: f64,

    /// UTF-8 bytes of the token, which may be part of a character
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bytes: Option<Vec<u8>>,
}

/// The token that the model generated at one position
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Logprob {
    /// Text of the token
    pub token: String,

    /// Log probability of the token
    pub logprob: f64,

    /// UTF-8 bytes of the token, which may be part of a character
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bytes: Option<Vec<u8>>,

    /// Most likely tokens at this position, as many as `top_logprobs` asked for
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub top_logprobs: Vec<TokenLogprob>,
}
