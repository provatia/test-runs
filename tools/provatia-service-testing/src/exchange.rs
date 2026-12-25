//! A request to a service and its answer, as a test sent and read them, and
//! the record of them that shows what an API description promises and no test
//! asks for.

use std::collections::BTreeSet;
use std::env;
use std::fs::OpenOptions;
use std::io::Write;
use std::thread;

use reqwest::header::{CONTENT_TYPE, HeaderMap, HeaderName};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

/// The variable that names the file each exchange is recorded in, a line of
/// JSON each, for `scripts/report-api-coverage.ts`. Without it none is.
const RECORD: &str = "PROVATIA_RECORDED_EXCHANGES";

/// A request and its answer, each read whole.
#[derive(Debug, Clone, Copy)]
pub struct Exchange<'a> {
    /// The method of the request.
    pub method: &'a Method,
    /// The path of the request, without its query.
    pub path: &'a str,
    /// The query of the request.
    pub query: Option<&'a str>,
    /// The header fields of the request.
    pub fields: &'a HeaderMap,
    /// The body of the request, where it was sent whole.
    pub sent: Option<&'a [u8]>,
    /// The status of the answer.
    pub status: StatusCode,
    /// The header fields of the answer.
    pub headers: &'a HeaderMap,
    /// The body of the answer.
    pub body: &'a [u8],
}

impl Exchange<'_> {
    /// The media type of the answer, without parameters; empty when it names
    /// none, or one that is not visible ASCII.
    #[must_use]
    pub fn content_type(&self) -> &str {
        self.headers
            .get(CONTENT_TYPE)
            // A value that is not visible ASCII is no media type a
            // description names, so it is reported as undescribed.
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.split(';').next())
            .unwrap_or_default()
            .trim()
    }

    /// Appends the exchange, with the operation of the path template
    /// `template`, to the file that [`RECORD`] names, if any: the test, what
    /// was asked and answered by name, and no value.
    pub(crate) fn record(&self, template: &str) {
        let Some(file) = env::var_os(RECORD) else {
            return;
        };
        let answered: Option<Value> = serde_json::from_slice(self.body).ok();
        let sent = self.sent.and_then(|sent| serde_json::from_slice(sent).ok());
        let query = self.query.unwrap_or_default();
        let parameters: BTreeSet<&str> = query
            .split('&')
            .filter_map(|pair| pair.split('=').next())
            .filter(|name| !name.is_empty())
            .collect();
        let code = answered.as_ref().map(|answered| &answered["code"]);
        let line = json!({
            "test": thread::current().name(),
            "operation": format!("{} {template}", self.method),
            "status": self.status.as_str(),
            "code": code,
            "parameters": parameters,
            "fields": names(self.fields),
            "sent": sent.as_ref().map(members),
            "headers": names(self.headers),
            "answered": answered.as_ref().map(members),
        });
        // One write for a line, since every test process appends to the file.
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(file)
            .and_then(|mut file| file.write_all(format!("{line}\n").as_bytes()))
            .expect("the exchange is recorded");
    }
}

/// The names of the header fields `fields`.
fn names(fields: &HeaderMap) -> BTreeSet<&str> {
    fields.keys().map(HeaderName::as_str).collect()
}

/// The JSON pointer of each member within `value`, an element of an array
/// being `*`.
fn members(value: &Value) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut left = vec![(String::new(), value)];
    while let Some((pointer, value)) = left.pop() {
        match value {
            Value::Object(object) => {
                for (name, member) in object {
                    let pointer = format!("{pointer}/{name}");
                    found.insert(pointer.clone());
                    left.push((pointer, member));
                }
            }
            Value::Array(elements) => {
                left.extend(
                    elements
                        .iter()
                        .map(|element| (format!("{pointer}/*"), element)),
                );
            }
            _ => {}
        }
    }
    found
}
