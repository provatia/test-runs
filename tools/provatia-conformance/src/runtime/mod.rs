//! The runtime fixtures on `provatia-qti-runtime`: it opens the session of a
//! fixture, applies the inputs of its steps, and reports the session's state.
//! It also runs the items that tests write, one answer at a time.

mod answers;
mod content;
mod input;
mod report;
mod session;
mod value;

use serde::de::DeserializeOwned;
use serde_json::Value as Json;

use crate::runner::Engine;

pub use answers::{assert_scores_are_read_as_run, score_by};
pub use input::apply;
pub use session::{OpenSession, open, parse_timestamp};

/// Why a request does not lead to a session, or to its next state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The runtime rejected it.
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

/// The runtime, with the session of the fixture being run once it is open.
#[derive(Default)]
pub(crate) struct Runtime(Option<OpenSession>);

impl Engine for Runtime {
    fn open(&mut self, request: &Json) -> Result<Json, Refusal> {
        let (opened, at) = open(request)?;
        Ok(report::report(self.0.insert(opened), at))
    }

    fn apply(&mut self, input: &Json, at: &str) -> (Result<(), Refusal>, Json) {
        let (Some(session), Some(at)) = (self.0.as_mut(), parse_timestamp(at)) else {
            let refusal = "no session is open, or the input has no RFC 3339 time".into();
            return (Err(refusal), Json::Null);
        };
        let applied = apply(session, input, at);
        (applied, report::report(session, at))
    }
}

/// What `json`, a request or a part of one, asks for.
fn read<T: DeserializeOwned>(json: &Json) -> Result<T, Refusal> {
    T::deserialize(json).map_err(|error| Refusal::Error(format!("{json}: {error}")))
}
