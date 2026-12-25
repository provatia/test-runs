//! The adapter of the conformance suite for `provatia-qti-runtime`: it reads
//! the runner's requests from standard input and answers each on standard
//! output, by the protocol of `conformance/README.md`.

mod report;

use std::io::{self, Write};

use provatia_runtime_adapter::{OpenSession, Refusal, apply, open, parse_timestamp};
use serde_json::{Value as Json, json};

fn main() -> io::Result<()> {
    let mut running = None;
    let mut output = io::stdout().lock();
    for line in io::stdin().lines() {
        let answer = answer(&mut running, &line?).unwrap_or_else(|refusal| match refusal {
            Refusal::Rejected => json!({ "rejected": true }),
            Refusal::Pending(reason) => json!({ "pending": on_one_line(&reason) }),
            Refusal::Error(message) => json!({ "error": on_one_line(&message) }),
        });
        writeln!(output, "{answer}")?;
        output.flush()?;
    }
    Ok(())
}

/// `reason`, which holds a line for each fault of a document, on the one line
/// that the runner's report has for it.
fn on_one_line(reason: &str) -> String {
    reason.lines().collect::<Vec<_>>().join("; ")
}

/// The report that answers `request`: an open request replaces the session of
/// the fixture being run, and an input request applies to it.
fn answer(running: &mut Option<OpenSession>, request: &str) -> Result<Json, Refusal> {
    let request: Json = serde_json::from_str(request).map_err(|error| error.to_string())?;
    if let Some(session) = request.get("open") {
        *running = None;
        let (opened, at) = open(session)?;
        let report = report::report(&opened, at);
        *running = Some(opened);
        return Ok(json!({ "report": report }));
    }
    let running = running.as_mut().ok_or("no session is open")?;
    let at = request["at"].as_str().and_then(parse_timestamp);
    let at = at.ok_or("the input has no RFC 3339 time")?;
    let rejected = match apply(running, &request["input"], at) {
        Ok(()) => false,
        Err(Refusal::Rejected) => true,
        Err(refusal) => return Err(refusal),
    };
    Ok(json!({ "rejected": rejected, "report": report::report(running, at) }))
}
