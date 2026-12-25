//! The answers of the assessment platform's API to the tests, each read
//! whole and checked against the description its handlers generate, as
//! [`Description`] checks a response.

use std::sync::LazyLock;

use provatia_platform::csv::Records;
use provatia_platform::endpoints::DESCRIPTION;
use provatia_service_testing::{Description, Exchange};
use reqwest::header::{CONTENT_TYPE, HeaderMap};
use reqwest::{RequestBuilder, StatusCode};
use serde::de::DeserializeOwned;
use serde_json::Value;

/// The description the assessment platform's handlers generate.
static CHECKED_AGAINST: LazyLock<Description> = LazyLock::new(|| {
    Description::new(serde_json::from_str(&DESCRIPTION).expect("the description is JSON"))
});

/// An answer of the assessment platform's API, read whole.
#[derive(Debug)]
pub(crate) struct Answer {
    status: StatusCode,
    headers: HeaderMap,
    body: Vec<u8>,
}

impl Answer {
    /// The status, which the description describes for the operation.
    #[must_use]
    pub(crate) fn status(&self) -> StatusCode {
        self.status
    }

    /// The header fields, of which the description checks those it names.
    #[must_use]
    pub(crate) fn headers(&self) -> &HeaderMap {
        &self.headers
    }

    /// The media type, without parameters; empty when the answer names
    /// none, or one that is not visible ASCII, which the description's
    /// check then finds undescribed.
    #[must_use]
    pub(crate) fn content_type(&self) -> &str {
        self.headers
            .get(CONTENT_TYPE)
            // A value that is not visible ASCII names no media type of the
            // description, so nothing is lost by reading it as none.
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.split(';').next())
            .unwrap_or_default()
            .trim()
    }

    /// The body, as it arrived.
    #[must_use]
    pub(crate) fn body(&self) -> &[u8] {
        &self.body
    }

    /// The body, read as JSON into `T`.
    ///
    /// # Panics
    ///
    /// Panics if the body is not JSON of `T`'s form.
    #[must_use]
    pub(crate) fn json<T: DeserializeOwned>(&self) -> T {
        serde_json::from_slice(&self.body)
            .unwrap_or_else(|error| panic!("the body is JSON ({error}): {}", self.text()))
    }

    /// The body, read as JSON, of an answer with the status `status`.
    ///
    /// # Panics
    ///
    /// Panics if the answer has another status, or its body is not JSON.
    #[track_caller]
    pub(crate) fn json_with(&self, status: StatusCode) -> Value {
        assert_eq!(self.status, status, "{}", self.text());
        self.json()
    }

    /// The body, as text.
    ///
    /// # Panics
    ///
    /// Panics if the body is not UTF-8.
    #[must_use]
    pub(crate) fn text(&self) -> &str {
        std::str::from_utf8(&self.body).expect("the body is UTF-8")
    }

    /// The columns `names` of each row of the body, comma-separated values,
    /// found by the header, so that a column added elsewhere moves none.
    ///
    /// # Panics
    ///
    /// Panics if the body is not comma-separated values, or lacks a column.
    #[must_use]
    pub(crate) fn columns<const N: usize>(&self, names: [&str; N]) -> Vec<[String; N]> {
        let records: Vec<Vec<String>> = Records::new(self.text(), usize::MAX)
            .map(|record| record.expect("comma-separated values").fields)
            .collect();
        let (header, rows) = records.split_first().expect("a header");
        let positions = names.map(|name| {
            header
                .iter()
                .position(|column| column == name)
                .unwrap_or_else(|| panic!("the column {name} is among {header:?}"))
        });
        rows.iter()
            .map(|row| positions.map(|position| row[position].clone()))
            .collect()
    }
}

/// A request to the assessment platform's API, whose answer is checked.
pub(crate) trait SendChecked {
    /// Sends the request, reads its answer whole, and fails the test
    /// unless the description describes it.
    fn send_checked(self) -> impl Future<Output = Answer> + Send;
}

impl SendChecked for RequestBuilder {
    /// # Panics
    ///
    /// Panics if the request is not valid, the instance does not answer,
    /// or the description does not describe the answer.
    async fn send_checked(self) -> Answer {
        let (client, request) = self.build_split();
        let request = request.expect("the request is valid");
        let (method, url) = (request.method().clone(), request.url().clone());
        let response = client.execute(request).await.expect("the instance answers");
        let answer = Answer {
            status: response.status(),
            headers: response.headers().clone(),
            body: response.bytes().await.expect("the body is read").to_vec(),
        };
        CHECKED_AGAINST.check(&Exchange {
            method: &method,
            path: url.path(),
            status: answer.status,
            headers: &answer.headers,
            body: &answer.body,
        });
        answer
    }
}
