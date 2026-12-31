//! Storing a document of the item bank in the kernel, once for the request
//! that states it: recorded before its outcome is known, so that the audit
//! trail tells of one whose answer was lost, and recorded again with what the
//! assessment platform keeps of it.

use std::fmt::Display;
use std::str::FromStr;

use provatia_kernel_client::{Client, ContentId, ProblemCode, RequestError, Root, RootId};
use provatia_qti::Identifier;
use serde_json::json;
use sqlx::PgConnection;

use super::ContentKind;
use super::questions::places::no_root;
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, change_once};
use crate::api::idempotency::Once;
use crate::api::kernel;
use crate::api::problem::ApiError;
use crate::id::{OrganizationId, TestId};
use crate::kernel::SETTLING_TIME;
use crate::records::event_type::EventType;
use crate::records::{AuditRecord, Event, unconfirmed};
use crate::state::ApiState;

/// The path of a test's document in its root.
pub(super) const TEST_PATH: &str = "test.xml";

/// The actions recorded of a test that is assembled, revised, or made from a
/// template: before its outcome is known, and then.
const ASSEMBLE: [&str; 2] = ["content.assemble_unconfirmed", "content.assemble"];

/// Those of any other document that is written.
pub(super) const WRITE: [&str; 2] = ["content.write_unconfirmed", "content.write"];

/// A document to store.
#[derive(Debug)]
pub(super) struct Document<'a, I> {
    /// The actions recorded of it, [`WRITE`] or those of an assembly.
    pub(super) actions: [&'static str; 2],
    /// The kind of the content object it is a version of.
    pub(super) kind: ContentKind,
    /// The content object whose next version it is, and the version it is to
    /// follow, where a later one is refused; a new one without.
    pub(super) of: Option<(I, Option<u32>)>,
    /// The root that holds it.
    pub(super) root: &'a RootId,
    /// The JSON pointer of the member of the request that names the root, if
    /// one does.
    pub(super) root_named_by: Option<&'static str>,
    /// Its path in the root.
    pub(super) path: &'a str,
    /// The QTI identifier it declares.
    pub(super) qti_identifier: &'a Identifier,
    /// The document itself.
    pub(super) xml: String,
}

impl<'a> Document<'a, TestId> {
    /// The document `xml` of the next version of `test`, or of a new test
    /// without one, in `root`, which holds what it refers to.
    pub(super) fn of_test(
        test: Option<TestId>,
        root: &'a RootId,
        qti_identifier: &'a Identifier,
        xml: String,
    ) -> Self {
        Self {
            actions: ASSEMBLE,
            kind: ContentKind::Test,
            of: test.map(|test| (test, None)),
            root,
            root_named_by: None,
            path: TEST_PATH,
            qti_identifier,
            xml,
        }
    }
}

/// The QTI identifier of a test stored in `root` that is given none: a root
/// of its own, whose identifier no other root has.
pub(super) fn generated(root: &Root) -> Identifier {
    Identifier::try_from(format!("assembled-{}", root.id))
        .expect("a root's identifier after a word is a QTI identifier")
}

/// The version that a request of `organization` which `once` repeats
/// stored; `None` for a request that repeats no completed one.
///
/// # Errors
///
/// Returns the database's error, or refuses the key of another request.
pub(super) async fn earlier<I: FromStr>(
    state: &ApiState,
    organization: OrganizationId,
    once: &Once,
) -> Result<Option<(I, u32)>, ApiError> {
    let version = once.earlier(state.pool(), organization).await?;
    version.as_deref().map(named).transpose()
}

/// Stores `document`, once for the request `once` of `authenticated`, asking
/// the kernel with `client`, and records it, with what `keep` stores of the
/// content object and the number of the version. Returns both. A repeat of a
/// request that failed on its way ends what that began, since the kernel
/// answers each of its keys as before, unless what the document is made of
/// has changed meanwhile, as by a colleague's revision of the test: then the
/// repeat stores another version.
///
/// # Errors
///
/// Answers as [`refusal`] what the kernel does not store, or returns the
/// failure of the database, or refuses the key of another request.
pub(super) async fn store<I: Copy + Display + FromStr>(
    (state, client): (&ApiState, &Client),
    authenticated: &Authenticated,
    once: &Once,
    document: Document<'_, I>,
    keep: impl AsyncFnOnce(&mut PgConnection, (I, u32)) -> Result<(), sqlx::Error>,
) -> Result<(I, u32), ApiError> {
    let organization = authenticated.organization();
    let Document {
        actions: [not_known, known],
        kind,
        of,
        root,
        root_named_by,
        path,
        qti_identifier,
        xml,
    } = document;
    let key = once.kernel_key(organization, &format!("document {xml}"));
    let asked = async {
        match of {
            None => client.create_content((root, path), xml, &key).await,
            Some((content, follows)) => {
                let content = ContentId::from(content.to_string());
                client
                    .create_content_version((&content, follows), (root, path), xml, &key)
                    .await
            }
        }
    };
    let about = of.map_or_else(
        || organization.to_string(),
        |(content, _)| content.to_string(),
    );
    let version = unconfirmed::ask(
        state.pool(),
        organization,
        authenticated.staff_actor(),
        &key,
        &AuditRecord::new(not_known, &about),
        SETTLING_TIME,
        asked,
    )
    .await?
    .map(|stored| format!("{}/versions/{}", stored.id, stored.version))
    .map_err(|error| refusal(&error, root_named_by, path))?;
    let stored: (I, u32) = named(&version)?;
    change_once(
        &state.database,
        organization,
        authenticated.actor(),
        Access::Scope(Scope::ContentWrite),
        once,
        async |transaction| {
            unconfirmed::delete(transaction, &key).await?;
            keep(transaction, stored).await?;
            let record = AuditRecord::new(known, &version);
            let event = Event {
                kind: EventType::ContentVersioned,
                resource: stored.0.to_string(),
                state: json!({
                    "kind": kind,
                    "qti_identifier": qti_identifier,
                    "version": stored.1,
                }),
            };
            Ok((version, Changed::new(stored, record, vec![event])))
        },
        async |transaction, version| {
            unconfirmed::delete(transaction, &key).await?;
            named(&version)
        },
    )
    .await
}

/// The answer to a document at `path` that the kernel did not store in a
/// root, which the member `root_named_by` of the request names, if any: 404
/// for the next version of what was deleted, the refusal of a root that the
/// item bank lacks, or what the kernel refuses, with its code and
/// diagnostics, or its failure.
pub(super) fn refusal(error: &RequestError, root_named_by: Option<&str>, path: &str) -> ApiError {
    match (error.problem().map(|problem| &problem.code), root_named_by) {
        (Some(ProblemCode::NotFound), _) => ApiError::not_found("the content object was deleted"),
        (Some(ProblemCode::InvalidRequest), Some(member)) => no_root(member),
        _ => kernel::document_refusal(error, path),
    }
}

/// The version of a content object that `version`, written
/// `<content>/versions/<n>`, names, as the kernel answered or a stored
/// idempotency key holds it.
fn named<I: FromStr>(version: &str) -> Result<(I, u32), ApiError> {
    version
        .split_once("/versions/")
        .and_then(|(content, number)| Some((content.parse().ok()?, number.parse().ok()?)))
        .ok_or_else(|| {
            ApiError::internal(
                "a version stored is not named as one",
                [("version", json!(version))],
            )
        })
}
