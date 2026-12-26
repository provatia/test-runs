//! The interpreter of the runtime fixtures of the conformance suite: it opens
//! the session of a fixture and applies the inputs of its steps. It also runs
//! the items that tests write, one answer at a time.

mod answers;
mod content;
mod input;
mod session;
mod value;

use serde::de::DeserializeOwned;
use serde_json::Value as Json;

pub use answers::{assert_scores_are_read_as_run, score_by};
pub use content::item_content;
pub use input::apply;
pub use session::{OpenSession, open, parse_timestamp};

/// Why a request does not lead to a session, or to its next state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The runtime rejected it, whose reason the protocol does not carry.
    Rejected,
    /// The runtime does not run the content, for the reason given.
    Pending(String),
    /// It cannot be carried out, for the reason given: a document does not
    /// read, or the request asks for what the session does not have.
    Error(String),
}

impl<T: Into<String>> From<T> for Refusal {
    fn from(message: T) -> Self {
        Self::Error(message.into())
    }
}

/// What `json`, a request or a part of one, asks for.
fn read<T: DeserializeOwned>(json: &Json) -> Result<T, Refusal> {
    T::deserialize(json).map_err(|error| Refusal::Error(format!("{json}: {error}")))
}
