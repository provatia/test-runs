//! The adapter of the conformance suite for `provatia-qti-runtime`: it reads
//! the runner's requests from standard input and answers each on standard
//! output, by the protocol of `conformance/README.md`.
//!
//! A session the runtime does not run, and an input of a kind it does not
//! apply, are answered with `pending`, naming why, and the creation of a
//! session the runtime rejects with `rejected`.

mod report;

use std::io::{self, BufRead, Read, Write};

use provatia_runtime_adapter::{Applied, OpenError, OpenSession, apply, parse_timestamp};
use serde_json::{Value as Json, json};

/// The maximum length of a request read, in bytes: a request carries one
/// input of a fixture, a few kilobytes, so a longer line is no request, and
/// the adapter stops.
const MAX_REQUEST_BYTES: u64 = 1 << 20;

fn main() -> io::Result<()> {
    let mut open: Option<OpenSession> = None;
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    loop {
        let mut line = String::new();
        let length = (&mut input).take(MAX_REQUEST_BYTES).read_line(&mut line)?;
        if length == 0 {
            return Ok(());
        }
        if !line.ends_with('\n') && u64::try_from(length).ok() == Some(MAX_REQUEST_BYTES) {
            return Err(io::Error::other(format!(
                "a request exceeds {MAX_REQUEST_BYTES} bytes"
            )));
        }
        let answer = match serde_json::from_str::<Json>(&line) {
            Ok(request) => answer(&mut open, &request),
            Err(error) => json!({ "error": format!("the request is not JSON: {error}") }),
        };
        writeln!(output, "{answer}")?;
        output.flush()?;
    }
}

/// The answer to `request`: an open request replaces the session of the
/// fixture being run, and an input request applies to it.
fn answer(open: &mut Option<OpenSession>, request: &Json) -> Json {
    if let Some(session) = request.get("open") {
        *open = None;
        return match provatia_runtime_adapter::open(session) {
            Ok((started, at)) => {
                let report = report::report(&started, at);
                *open = Some(started);
                json!({ "report": report })
            }
            Err(OpenError::Rejected) => json!({ "rejected": true }),
            Err(OpenError::Pending(reason)) => json!({ "pending": reason }),
            Err(OpenError::Error(message)) => json!({ "error": message }),
        };
    }
    let (Some(input), Some(at)) = (request.get("input"), request.get("at")) else {
        return json!({ "error": format!("{request} is neither an open nor an input request") });
    };
    let Some(running) = open.as_mut() else {
        return json!({ "error": "an input arrived before a session was opened" });
    };
    let Some(at) = at.as_str().and_then(parse_timestamp) else {
        return json!({ "error": format!("{at} is not an RFC 3339 timestamp") });
    };
    match apply(running, input, at) {
        Ok(Applied::Accepted) => json!({ "report": report::report(running, at) }),
        Ok(Applied::Rejected) => {
            json!({ "rejected": true, "report": report::report(running, at) })
        }
        Ok(Applied::Pending(reason)) => json!({ "pending": reason }),
        Err(message) => json!({ "error": message }),
    }
}
