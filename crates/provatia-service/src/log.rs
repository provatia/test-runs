//! Log records, written to standard output as one JSON object per line.
//!
//! A record carries its time, level, and message, the trace and span of the
//! current OpenTelemetry context when there is one, and the fields given.
//! Whoever reads the process's output reads the records, so no field may
//! hold a secret (an API credential, a candidate session token, a key),
//! anything learnt about a person (a candidate identifier or response, a
//! learner's claims), or a content body.

use std::error::Error;
use std::io::Write;

use opentelemetry::Context;
use opentelemetry::trace::TraceContextExt;
use serde_json::{Map, Value};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

/// Writes a record of an event of normal operation.
pub fn info(message: &str, fields: impl IntoIterator<Item = (&'static str, Value)>) {
    write(Level::Info, message, fields);
}

/// Writes a record of a failure that passes by itself, such as that of a
/// request to another service that is repeated, or that a metric counts.
pub fn warning(message: &str, fields: impl IntoIterator<Item = (&'static str, Value)>) {
    write(Level::Warning, message, fields);
}

/// Writes a record of a failure that no metric counts, of which an operator
/// learns by the records of this level alone (`docs/operating.md`, "What to
/// watch").
pub fn error(message: &str, fields: impl IntoIterator<Item = (&'static str, Value)>) {
    write(Level::Error, message, fields);
}

/// `error` followed by its `source()` chain, joined by `: `, to put an error
/// in a record's message or field. The `Display` of an error of this
/// repository leaves out its cause; where that of a library ends with it, the
/// cause is not written again.
#[must_use]
pub fn chain(error: &dyn Error) -> String {
    let mut text = error.to_string();
    let mut cause = error.source();
    while let Some(error) = cause {
        let words = error.to_string();
        if !text.ends_with(&words) {
            text.push_str(": ");
            text.push_str(&words);
        }
        cause = error.source();
    }
    text
}

/// How serious a record is, as [`info`], [`warning`], and [`error`] say.
#[derive(Clone, Copy)]
enum Level {
    Info,
    Warning,
    Error,
}

impl Level {
    /// The level's name in a record.
    fn as_str(self) -> &'static str {
        match self {
            Level::Info => "info",
            Level::Warning => "warning",
            Level::Error => "error",
        }
    }
}

/// Writes a record of `message` at `level`, with `fields`.
fn write(level: Level, message: &str, fields: impl IntoIterator<Item = (&'static str, Value)>) {
    let record = record(level, message, fields);
    #[cfg(feature = "capture")]
    capture::keep(&record);
    // A record that cannot be written, as when standard output is closed, is
    // lost; the process goes on serving.
    let _ = writeln!(std::io::stdout().lock(), "{record}");
}

/// The record of `message` at `level`, with `fields`, timed now, in the
/// trace of the current context.
fn record(
    level: Level,
    message: &str,
    fields: impl IntoIterator<Item = (&'static str, Value)>,
) -> Value {
    let mut record = Map::new();
    // RFC 3339 writes the years 0 to 9999 only; a clock outside them leaves
    // the time empty and the record otherwise whole.
    let time = OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .unwrap_or_default();
    record.insert("time".to_owned(), Value::String(time));
    record.insert("level".to_owned(), Value::String(level.as_str().to_owned()));
    record.insert("message".to_owned(), Value::String(message.to_owned()));
    let context = Context::current();
    let span = context.span();
    let span = span.span_context();
    if span.is_valid() {
        record.insert(
            "trace_id".to_owned(),
            Value::String(span.trace_id().to_string()),
        );
        record.insert(
            "span_id".to_owned(),
            Value::String(span.span_id().to_string()),
        );
    }
    for (name, value) in fields {
        record.insert(name.to_owned(), value);
    }
    Value::Object(record)
}

/// The records kept for tests, besides those written to standard output.
#[cfg(feature = "capture")]
pub mod capture {
    use std::sync::{Arc, Mutex, PoisonError, Weak};

    use serde_json::Value;
    use tokio::sync::Notify;

    /// The records of one capture, in the order they were written.
    #[derive(Debug, Default)]
    pub struct Records {
        /// The records kept.
        pub kept: Mutex<Vec<Value>>,
        /// Woken as each record is kept.
        pub written: Notify,
    }

    /// The live captures, each of which keeps every record written.
    static CAPTURES: Mutex<Vec<Weak<Records>>> = Mutex::new(Vec::new());

    /// Starts keeping every record written by any thread of the process,
    /// until the records returned are dropped.
    #[must_use]
    pub fn start() -> Arc<Records> {
        let records = Arc::default();
        CAPTURES
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Arc::downgrade(&records));
        records
    }

    /// Adds `record` to each live capture, and forgets the dropped ones.
    pub(super) fn keep(record: &Value) {
        CAPTURES
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|capture| {
                let Some(records) = capture.upgrade() else {
                    return false;
                };
                records
                    .kept
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(record.clone());
                records.written.notify_waiters();
                true
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::io;

    use opentelemetry::trace::{SpanContext, SpanId, TraceFlags, TraceId, TraceState};
    use serde_json::json;

    #[test]
    fn each_cause_of_an_error_is_written_once() {
        #[derive(Debug, thiserror::Error)]
        #[error("cannot connect")]
        struct Unreachable(#[source] sqlx::Error);
        let refused = sqlx::Error::Io(io::ErrorKind::ConnectionRefused.into());
        assert_eq!(
            chain(&Unreachable(refused)),
            "cannot connect: error communicating with database: connection refused"
        );
    }

    #[test]
    fn a_record_holds_its_time_level_message_and_fields() {
        let record = record(
            Level::Error,
            "a request failed",
            [("route", json!("/v1/items/{item}")), ("status", json!(500))],
        );
        let time = record["time"].as_str().expect("the time is text");
        assert!(OffsetDateTime::parse(time, &Rfc3339).is_ok(), "{time}");
        assert_eq!(record["level"], "error");
        assert_eq!(record["message"], "a request failed");
        assert_eq!(record["route"], "/v1/items/{item}");
        assert_eq!(record["status"], 500);
        assert_eq!(record.as_object().map(Map::len), Some(5));
    }

    #[test]
    fn a_record_in_a_trace_names_its_trace_and_span() {
        let span = SpanContext::new(
            TraceId::from_hex("4bf92f3577b34da6a3ce929d0e0e4736").expect("a trace identifier"),
            SpanId::from_hex("00f067aa0ba902b7").expect("a span identifier"),
            TraceFlags::SAMPLED,
            true,
            TraceState::default(),
        );
        let _attached = Context::current().with_remote_span_context(span).attach();
        let record = record(Level::Info, "request", []);
        assert_eq!(record["trace_id"], "4bf92f3577b34da6a3ce929d0e0e4736");
        assert_eq!(record["span_id"], "00f067aa0ba902b7");
    }
}
