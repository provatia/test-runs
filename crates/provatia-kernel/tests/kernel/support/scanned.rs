//! An attempt whose candidate answers with data that nothing else holds,
//! which the scans of the logs, the telemetry, and the event log look for.

use reqwest::{StatusCode, Url};
use serde_json::json;

use super::documents::{ITEM_TYPE, TEST_TYPE, item_of, item_ref, package, test};
use super::sensitive::register;
use super::{CandidateAttempt, TenantClient};

/// The text a response, a comment, a file, a PNP document, and an item's
/// body carry in [`answer_with_sensitive_data`], which nothing else holds.
pub(crate) const RESPONSE: &str = "response-of-the-scan-9d2f";
pub(crate) const COMMENT: &str = "comment-of-the-scan-4b8a";
pub(crate) const FILE: &str = "file-of-the-scan-7e3c";
const CONTENT: &str = "The scan's probe reached Phobos at dawn.";
pub(crate) const SCANNED_CANDIDATE: &str = "candidate-of-the-scan-5c1e";

/// The name of the file the candidate uploads.
const FILE_NAME: &str = "notes.txt";

/// The value of [`PNP_DOCUMENT`] that the support it activates uses.
const READ_ALOUD: &str = "computer-read-aloud";

/// The PNP document of the attempt of [`answer_with_sensitive_data`], which
/// activates `spoken` at initialisation.
pub(crate) const PNP_DOCUMENT: &str = "<access-for-all-pnp xmlns=\"http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0\">\n  <spoken>\n    <reading-type>computer-read-aloud</reading-type>\n    <link-indication>none</link-indication>\n    <typing-echo>none</typing-echo>\n  </spoken>\n  <activate-at-initialization-set><spoken/></activate-at-initialization-set>\n</access-for-all-pnp>";

/// The data of [`answer_with_sensitive_data`] that the client registers as
/// it sends them (`support::sensitive`), which every scan looks for.
pub(crate) const SENT: [&str; 5] = [SCANNED_CANDIDATE, PNP_DOCUMENT, RESPONSE, COMMENT, FILE];

/// Runs, through `client`, an attempt of a test whose item, open to
/// comments, takes a text and a file, and has a `SCORE` a person scores,
/// started with [`PNP_DOCUMENT`]: the candidate answers the text, comments,
/// and uploads a file, each with text nothing else holds. Returns the
/// attempt, and the test's identifier.
pub(crate) async fn answer_with_sensitive_data(
    client: &TenantClient,
) -> (CandidateAttempt<&TenantClient>, String) {
    let body = format!(
        r#"<p>{CONTENT}</p>
           <p><qti-text-entry-interaction response-identifier="TEXT"/></p>
           <qti-upload-interaction response-identifier="RESPONSE"/>"#
    );
    let declarations = r#"<qti-response-declaration identifier="TEXT" cardinality="single" base-type="string"/>
           <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="file"/>
           <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" external-scored="human"/>"#;
    let members = format!(
        r#"<qti-item-session-control allow-comment="true"/>{}"#,
        item_ref("I1", "items/scan.xml")
    );
    let (import, delivery) = client
        .deliver(&package(&[
            (TEST_TYPE, "test.xml".to_owned(), test("scan", &members)),
            (
                ITEM_TYPE,
                "items/scan.xml".to_owned(),
                item_of("scan", declarations, &body),
            ),
        ]))
        .await;
    let (id, token) = client
        .start_attempt_with(
            &delivery,
            &json!({ "candidate": SCANNED_CANDIDATE, "pnp_document": PNP_DOCUMENT }),
        )
        .await;
    let attempt = CandidateAttempt {
        tenant: client,
        delivery,
        id,
        token,
    };
    attempt.view().await;
    for answer in [
        attempt
            .save_responses(
                "I1",
                "save-1",
                0,
                &json!({ "TEXT": { "base": { "string": RESPONSE } } }),
            )
            .await,
        attempt.comment("I1", "comment-1", 1, COMMENT).await,
        attempt
            .upload(
                "I1",
                ("file-1", 2),
                (FILE_NAME, "text/plain"),
                FILE.as_bytes().to_vec(),
            )
            .await,
    ] {
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.text());
    }
    let test = import["tests"][0]["id"]
        .as_str()
        .expect("the import holds a test")
        .to_owned();
    (attempt, test)
}

/// Registers, for the installation the kernel at `url` serves, the data of
/// [`answer_with_sensitive_data`] that travel within a larger text or in a
/// query, which the client registers only whole or not at all: the item
/// body's text, a value of the PNP document, and the uploaded file's name.
pub(crate) fn register_parts(url: &Url) {
    for part in [CONTENT, READ_ALOUD, FILE_NAME] {
        register(url, part);
    }
}
