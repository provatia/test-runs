//! The runtime fixtures on `provatia-qti-runtime`: it opens the session of a
//! fixture, applies the inputs of its steps, and reports the session's state.
//! It also runs the items that tests write, one answer at a time.

mod answers;
mod content;
mod input;
mod report;
mod session;
mod value;

use provatia_qti_runtime::Timestamp;
use serde::de::DeserializeOwned;
use serde_json::Value as Json;

use session::{Tests, open_among};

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
pub(crate) struct Runtime {
    /// The session, and the time of the last input.
    session: Option<(OpenSession, Timestamp)>,
    tests: Tests,
}

impl Engine for Runtime {
    fn open(&mut self, request: &Json) -> Result<(), Refusal> {
        self.session = Some(open_among(&mut self.tests, request)?);
        Ok(())
    }

    fn apply(&mut self, input: &Json, at: &str) -> Result<(), Refusal> {
        let (session, last) = self.session.as_mut().ok_or("no session is open")?;
        *last = parse_timestamp(at).ok_or("the input has no RFC 3339 time")?;
        apply(session, input, *last)
    }

    fn report(&self) -> Json {
        self.session
            .as_ref()
            .map_or(Json::Null, |(session, at)| report::report(session, *at))
    }
}

/// What `json`, a request or a part of one, asks for.
fn read<T: DeserializeOwned>(json: &Json) -> Result<T, Refusal> {
    T::deserialize(json).map_err(|error| Refusal::Error(format!("{json}: {error}")))
}
