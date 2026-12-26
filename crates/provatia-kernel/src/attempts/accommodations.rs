//! Accommodations: the PNP document, in the QTI 3 profile of AccessForAll
//! PNP 3.0, that a client starts an attempt with, which applies to that
//! attempt alone: the additional testing time it declares, whether it grants
//! breaks, and the supports it names. The catalog cards it selects are
//! collected as the candidate is shown each document
//! ([`super::presentation::Catalogs`]).

use std::collections::BTreeMap;
use std::time::Duration;

use provatia_qti::Identifier;
use provatia_qti::pnp::{AdditionalTime, NamedSupport, PnpDocument};
use provatia_qti_runtime::TestContent;
use serde::Serialize;
use serde_json::Value;
use utoipa::ToSchema;

use crate::api::blocking;
use crate::api::problem::{ApiError, Code, Invalid};
use crate::database::Transaction;
use crate::id::AttemptId;

/// The longest PNP document an attempt is started with, in bytes of UTF-8.
/// Chosen, not measured: each result of the attempt carries the document.
pub(super) const MAX_PNP_DOCUMENT_BYTES: usize = 65_536;

/// The JSON pointer of the member of a start that holds the PNP document.
const MEMBER: &str = "/pnp_document";

/// The supports an attempt's PNP document names, each by the name of its
/// element, or for an element of another namespace by `ext:` and its local
/// name, as a card names a custom support, in the order of the document.
#[derive(Debug, Serialize, ToSchema)]
pub(super) struct Supports {
    /// The supports active when the attempt starts: those the
    /// `activate-at-initialization-set` names, and those the document
    /// assigns and names in no support set.
    active: Vec<String>,
    /// The supports the `activate-as-option-set` names, which the candidate
    /// may turn on.
    offered: Vec<String>,
    /// The supports the `prohibit-set` names, which neither of the others
    /// holds.
    prohibited: Vec<String>,
}

impl Supports {
    /// The supports `document` names; none without a document.
    pub(super) fn of(document: Option<&PnpDocument>) -> Self {
        let Some(supports) = document.map(PnpDocument::named_supports) else {
            return Self {
                active: Vec::new(),
                offered: Vec::new(),
                prohibited: Vec::new(),
            };
        };
        let names =
            |supports: Vec<NamedSupport<'_>>| supports.iter().map(ToString::to_string).collect();
        Self {
            active: names(supports.active),
            offered: names(supports.offered),
            prohibited: names(supports.prohibited),
        }
    }
}

/// Reads the member of a start that holds the PNP document: its XML text,
/// of at most [`MAX_PNP_DOCUMENT_BYTES`].
///
/// # Errors
///
/// Says why the value is not such a text.
pub(super) fn text(value: &Value) -> Result<String, String> {
    value
        .as_str()
        .filter(|text| text.len() <= MAX_PNP_DOCUMENT_BYTES)
        .map(str::to_owned)
        .ok_or_else(|| format!("must be a string of at most {MAX_PNP_DOCUMENT_BYTES} bytes"))
}

/// What an attempt takes from its PNP document once, at its start.
#[derive(Debug, Default)]
pub(super) struct Granted {
    /// The additional testing time, which adjusts every maximum time limit
    /// of the attempt ([`AdditionalTime::declared`]).
    pub(super) additional_time: Option<AdditionalTime>,
    /// Whether the candidate may take breaks
    /// ([`PnpDocument::grants_breaks`]).
    pub(super) breaks: bool,
}

/// What `text`, the PNP document of a start, grants the attempt.
///
/// # Errors
///
/// Refuses a document that is not well-formed XML or violates the profile,
/// naming each violation by its line and column, and one whose additional
/// testing time is refused (`invalid_request`).
pub(super) fn granted(text: &str) -> Result<Granted, ApiError> {
    let document = read(text)?;
    let additional_time = AdditionalTime::declared(&document).map_err(|error| {
        ApiError::invalid_request(vec![Invalid::field(MEMBER, error.to_string())])
    })?;
    Ok(Granted {
        additional_time,
        breaks: document.grants_breaks(),
    })
}

/// Reads the seconds a start adds to one timed unit: a whole number of 0 or
/// more.
///
/// # Errors
///
/// Says why the value is not such a number.
pub(super) fn additional_seconds(value: &Value) -> Result<u32, String> {
    value
        .as_u64()
        .and_then(|seconds| u32::try_from(seconds).ok())
        .ok_or_else(|| format!("must be a whole number of seconds from 0 to {}", u32::MAX))
}

/// The time added to each unit `seconds` names, each of which the test of
/// `content` holds: the test itself, or one of its test parts, sections,
/// or item references, those of its section documents included
/// (`specs/kernel/accommodations` "Additional time for each timed unit").
///
/// # Errors
///
/// Refuses a unit the test does not hold, naming it (`invalid_request`).
pub(super) fn unit_additional_time(
    content: &TestContent,
    seconds: &BTreeMap<String, u32>,
) -> Result<BTreeMap<Identifier, Duration>, ApiError> {
    let mut added = BTreeMap::new();
    let mut errors = Vec::new();
    for (unit, seconds) in seconds {
        match unit.parse::<Identifier>() {
            Ok(identifier) if content.holds_unit(&identifier) => {
                added.insert(identifier, Duration::from_secs(u64::from(*seconds)));
            }
            _ => errors.push(Invalid::field(
                provatia_api::json_pointer(&["additional_seconds", unit]),
                "the test holds no test part, section, or item reference of this identifier, \
                 and is not itself one",
            )),
        }
    }
    if errors.is_empty() {
        Ok(added)
    } else {
        Err(ApiError::invalid_request(errors))
    }
}

/// The stored PNP document of `attempt`.
pub(super) async fn load_pnp_document(
    transaction: &mut Transaction,
    attempt: AttemptId,
) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar("SELECT pnp_document FROM attempts WHERE attempt_id = $1")
        .bind(attempt)
        .fetch_one(&mut **transaction)
        .await
}

/// `text`, an attempt's stored PNP document, as read, off the asynchronous
/// runtime's workers; `None` without a document.
pub(super) async fn read_stored(text: Option<String>) -> Result<Option<PnpDocument>, ApiError> {
    match text {
        Some(text) => blocking::run(move || stored(&text)).await.map(Some),
        None => Ok(None),
    }
}

/// `text`, a PNP document the kernel stored, as read.
///
/// # Errors
///
/// Fails when the document no longer reads, which storing it checked,
/// naming the place of each violation alone, since a violation's message
/// quotes the document.
fn stored(text: &str) -> Result<PnpDocument, ApiError> {
    PnpDocument::read(text).map_err(|error| {
        let places: Vec<String> = error
            .diagnostics()
            .iter()
            .map(|diagnostic| diagnostic.position().to_string())
            .collect();
        ApiError::unusable_stored(
            "PNP document",
            &format!(
                "{} violations, at {}",
                places.len() + error.omitted(),
                places.join(", ")
            ),
        )
    })
}

/// Reads `text`, the member of a start that holds the PNP document.
///
/// # Errors
///
/// Refuses a document that is not well-formed XML or violates the profile
/// (`invalid_request`), naming each violation by its line and column.
fn read(text: &str) -> Result<PnpDocument, ApiError> {
    PnpDocument::read(text).map_err(|diagnostics| {
        let omitted = diagnostics.omitted();
        ApiError::new(
            Code::InvalidRequest,
            "the PNP document is not valid in the QTI 3 profile of AccessForAll PNP 3.0; errors \
             lists each violation",
        )
        .with_errors(
            diagnostics
                .into_iter()
                .map(|diagnostic| Invalid::field_diagnostic(MEMBER, &diagnostic)),
        )
        .with_omitted(omitted)
    })
}
