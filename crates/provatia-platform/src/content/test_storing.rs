//! Storing a test that the assessment platform writes: a root of its own
//! holds the versions of the items and the question sets that a request
//! names, and the test's document, which refers to them there, is stored
//! beside them and recorded once for the request. An assembled test and one
//! made from a template are both stored so.

use std::collections::HashMap;
use std::fmt::Display;

use provatia_api::{InvalidField, RequestError};
use provatia_kernel_client::{Client, ItemToPlace, ProblemCode, Root, RootId, SectionToPlace};
use provatia_qti::Identifier;
use serde_json::json;
use sqlx::PgConnection;

use super::ContentKind;
use super::questions::storing::named;
use super::test_assembly::qti_document::SCORE;
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, change_once};
use crate::api::idempotency::Once;
use crate::api::kernel;
use crate::api::problem::ApiError;
use crate::id::{OrganizationId, TestId};
use crate::records::event_type::EventType;
use crate::records::{AuditRecord, Event, unconfirmed};
use crate::state::ApiState;

/// The path of a test's document in its root.
const PATH: &str = "test.xml";

/// The sections of a test at most, those of its test parts together: room for
/// the 63 of TKA SD/MI and SMP/MTs, of which 60 each present one of two
/// versions of a question.
pub(super) const MAX_SECTIONS: usize = 100;

/// The items of a test at most, those of its question sets among them, the
/// most a root of the kernel is created holding.
pub(super) const MAX_ITEMS: usize = 1000;

/// The items and the question sets that a request names.
#[derive(Debug, Default)]
pub(super) struct ToPlace {
    items: Vec<ItemToPlace>,
    sets: Vec<SectionToPlace>,
    /// The JSON pointer that names each in the request, by that which names
    /// it in the request to the kernel.
    pointers: HashMap<String, String>,
}

impl ToPlace {
    /// Adds version `version` of `item`, or its latest, which `pointer` names.
    pub(super) fn item(&mut self, pointer: String, item: impl Display, version: Option<u32>) {
        let named = format!("/items/{}", self.items.len());
        self.pointers.insert(named, pointer);
        let item = item.to_string().into();
        self.items.push(ItemToPlace { item, version });
    }

    /// Adds version `version` of the question set `set`, or its latest, which
    /// `pointer` names.
    pub(super) fn question_set(
        &mut self,
        pointer: String,
        set: impl Display,
        version: Option<u32>,
    ) {
        let named = format!("/sections/{}", self.sets.len());
        self.pointers.insert(named, pointer);
        let section = set.to_string().into();
        self.sets.push(SectionToPlace { section, version });
    }

    /// Creates with `client` a root that holds each, in the order added, once
    /// for `key`.
    ///
    /// # Errors
    ///
    /// Refuses each that the item bank lacks, or lacks in its version, by its
    /// pointer; answers 404 for a repeat of a request whose root has lost one
    /// since, or returns the failure of the kernel.
    pub(super) async fn place(&self, client: &Client, key: &str) -> Result<Root, ApiError> {
        let root = client
            .create_root(&self.items, &self.sets, key)
            .await
            .map_err(|error| match error.problem() {
                Some(problem) if problem.code == ProblemCode::InvalidRequest => {
                    let missing = problem.errors.iter().filter_map(|entry| {
                        let pointer = self.pointers.get(entry.field.as_ref()?)?;
                        Some(InvalidField::new(pointer, entry.detail.clone()))
                    });
                    RequestError::Invalid(missing.collect()).into()
                }
                _ => kernel::document_refusal(&error, PATH),
            })?;
        if root.items.len() == self.items.len() && root.sections.len() == self.sets.len() {
            Ok(root)
        } else {
            Err(ApiError::not_found(
                "an item or a question set named was deleted since the request was first made",
            ))
        }
    }
}

/// An item and the number of its version.
pub(super) type ItemVersion = (String, u32);

/// The maximum that each of `items` declares for its `SCORE`, in order,
/// which `client` reads of each version once.
///
/// # Errors
///
/// Returns the failure of the kernel.
pub(super) async fn score_maxima(
    state: &ApiState,
    client: &Client,
    organization: OrganizationId,
    items: &[ItemVersion],
) -> Result<Vec<Option<f64>>, ApiError> {
    let named = |(item, version): &ItemVersion| (item.clone().into(), *version);
    let described = state
        .descriptions
        .of_items(client, organization, items.iter().map(named))
        .await
        .map_err(|error| kernel::failure(&error))?;
    let maximum = |item| described[&named(item)].outcome(SCORE)?.maximum;
    Ok(items.iter().map(maximum).collect())
}

/// The QTI identifier of a test stored in `root` that is given none: a root
/// of its own, whose identifier no other root has.
pub(super) fn generated(root: &Root) -> Identifier {
    Identifier::try_from(format!("assembled-{}", root.id))
        .expect("a root's identifier after a word is a QTI identifier")
}

/// The document of a test.
#[derive(Debug)]
pub(super) struct Written<'a> {
    /// The test whose next version it is; a new one without.
    pub(super) test: Option<TestId>,
    /// The root that holds what it refers to.
    pub(super) root: &'a RootId,
    /// The QTI identifier it declares.
    pub(super) qti_identifier: &'a Identifier,
    /// The document.
    pub(super) document: String,
}

/// Stores `written` in the kernel, asked with `client`, once for the request
/// `once` of `authenticated`, and records it, with what `keep` stores of the
/// test and the version. Returns both; a repeat returns those of the first
/// request.
///
/// # Errors
///
/// Returns what the kernel refuses, with its code and diagnostics, or its
/// failure or the database's; answers 404 for the next version of a test that
/// was deleted.
pub(super) async fn store(
    (state, client): (&ApiState, &Client),
    authenticated: &Authenticated,
    once: &Once,
    written: Written<'_>,
    keep: impl AsyncFnOnce(&mut PgConnection, (TestId, u32)) -> Result<(), sqlx::Error>,
) -> Result<(TestId, u32), ApiError> {
    let organization = authenticated.organization();
    let key = once.kernel_key(organization, "assemble test");
    let Written {
        test,
        root,
        qti_identifier,
        document,
    } = written;
    let asked = async {
        match test {
            None => client.create_test(root, PATH, document, &key).await,
            Some(test) => {
                let test = provatia_kernel_client::TestId::from(test.to_string());
                client
                    .create_test_version(&test, (root, PATH), document, &key)
                    .await
            }
        }
    };
    let about = test.map_or_else(|| organization.to_string(), |test| test.to_string());
    let created = unconfirmed::ask(
        state.pool(),
        organization,
        authenticated.staff_actor(),
        &key,
        &AuditRecord::new("content.assemble_unconfirmed", &about),
        asked,
    )
    .await?
    .map_err(|error| {
        if error.is_refused_with(&ProblemCode::NotFound) {
            ApiError::not_found("the test was deleted")
        } else {
            kernel::document_refusal(&error, PATH)
        }
    })?;
    let version = format!("{}/versions/{}", created.id, created.version);
    let stored: (TestId, u32) = named(&version)?;
    change_once(
        &state.database,
        organization,
        authenticated.actor(),
        Access::Scope(Scope::ContentWrite),
        once,
        async |transaction| {
            unconfirmed::delete(transaction, &key).await?;
            keep(transaction, stored).await?;
            let record = AuditRecord::new("content.assemble", &version);
            let event = Event {
                kind: EventType::ContentVersioned,
                resource: stored.0.to_string(),
                state: json!({
                    "kind": ContentKind::Test,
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
