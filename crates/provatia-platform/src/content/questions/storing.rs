//! Storing a question, a passage, a question set, or a test whose questions
//! were exchanged in the kernel, once for the request that states it.

use std::fmt::Display;
use std::str::FromStr;

use provatia_api::fingerprint;
use provatia_kernel_client::{Client, PlacedItem, ProblemCode, RequestError, ResourceId, RootId};
use provatia_qti::Identifier;
use serde_json::json;

use super::documents::passage::Passage;
use super::documents::spoken::{MODULE, module_path};
use super::documents::{Answers, Question};
use super::places::{Place, no_root};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, change_once};
use crate::api::idempotency::Once;
use crate::api::kernel;
use crate::api::problem::ApiError;
use crate::content::ContentKind;
use crate::content::question_sets::{self, QuestionSet, StoredSet};
use crate::id::OrganizationId;
use crate::records::event_type::EventType;
use crate::records::{AuditRecord, Event, unconfirmed};
use crate::state::ApiState;

/// Where a document is stored.
#[derive(Debug)]
pub(crate) enum Target<I> {
    /// As version 1 of a new content object, in this root or, without one, in
    /// a root of its own.
    New(Option<RootId>),
    /// As the next version of the content object, at the place of an earlier
    /// one.
    NextVersion(I, Place),
}

/// What is stored.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Written<'a> {
    /// A question, as an item.
    Question(&'a Question),
    /// A passage, as a stimulus.
    Passage(&'a Passage),
    /// A page of instructions that templates hold, as an item, by its QTI
    /// identifier and its document.
    Instructions(&'a str, &'a str),
    /// A question set, as a section, whose items its root holds as placed,
    /// with the points they give together.
    QuestionSet(&'a QuestionSet, &'a [PlacedItem], Option<f64>),
    /// The document of a test whose questions were exchanged, which follows
    /// this version of it.
    ExchangedTest(&'a str, u32),
}

impl Written<'_> {
    /// The kind of its content object.
    const fn kind(self) -> ContentKind {
        match self {
            Self::Question(_) | Self::Instructions(..) => ContentKind::Item,
            Self::Passage(_) => ContentKind::Stimulus,
            Self::QuestionSet(..) => ContentKind::Section,
            Self::ExchangedTest(..) => ContentKind::Test,
        }
    }

    /// The QTI identifier of its new document, which names its path: its own,
    /// or one derived from `key`, so that a repeat writes the same document.
    fn identifier(self, key: &str) -> Identifier {
        let digest = fingerprint("identifier of a question", &[key.as_bytes()]);
        let digest = base16ct::lower::encode_string(&digest[..16]);
        let name = match self {
            Self::Question(_) => format!("question-{digest}"),
            Self::Passage(_) => format!("passage-{digest}"),
            Self::Instructions(identifier, _) => identifier.to_owned(),
            Self::QuestionSet(..) => format!("question-set-{digest}"),
            Self::ExchangedTest(..) => format!("test-{digest}"),
        };
        Identifier::try_from(name).expect("a word and hexadecimal digits are a QTI identifier")
    }

    /// Its document, which declares `identifier`.
    fn document(self, identifier: &Identifier) -> String {
        match self {
            Self::Question(question) => question.document(identifier),
            Self::Passage(passage) => passage.document(identifier),
            Self::QuestionSet(set, placed, _) => set.document(identifier, placed),
            Self::Instructions(_, document) | Self::ExchangedTest(document, _) => {
                document.to_owned()
            }
        }
    }

    /// The version it is to follow, where the content object may have a
    /// later one by now.
    const fn follows(self) -> Option<u32> {
        match self {
            Self::ExchangedTest(_, version) => Some(version),
            Self::Question(_)
            | Self::Passage(_)
            | Self::Instructions(..)
            | Self::QuestionSet(..) => None,
        }
    }

    /// What is kept of version `version` of the question set `identifier`,
    /// if it is one: the kernel holds the whole of the others.
    fn stored_set(self, version: u32, identifier: &Identifier) -> Option<StoredSet> {
        let Self::QuestionSet(set, placed, points) = self else {
            return None;
        };
        Some(StoredSet {
            version,
            qti_identifier: identifier.as_str().to_owned(),
            question_set: set.clone(),
            item_versions: placed.iter().map(|item| item.version).collect(),
            points,
        })
    }
}

/// Stores in `root`, with `client` and under the idempotency key `key`, the
/// module that `question` loads, if any, which another question of the root
/// may have stored.
///
/// # Errors
///
/// Returns the failure of the kernel.
pub(crate) async fn store_module(
    client: &Client,
    root: &RootId,
    question: &Question,
    key: &str,
) -> Result<(), RequestError> {
    if !matches!(question.answers, Answers::Spoken(_)) {
        return Ok(());
    }
    match client
        .create_asset(
            root,
            &module_path(),
            "text/javascript",
            MODULE.as_bytes(),
            key,
        )
        .await
    {
        Err(error) if error.is_refused_with(&ProblemCode::PathInUse) => Ok(()),
        stored => stored,
    }
}

/// The version that a request of `organization` which `once` repeats
/// stored; `None` for a request that repeats no completed one.
///
/// # Errors
///
/// Returns the database's error, or refuses the key of another request.
pub(crate) async fn earlier<I: FromStr>(
    state: &ApiState,
    organization: OrganizationId,
    once: &Once,
) -> Result<Option<(I, u32)>, ApiError> {
    let version = once.earlier(state.pool(), organization).await?;
    version.as_deref().map(named).transpose()
}

/// Stores the document of `written` at `target`, once for the request `once`
/// of `authenticated`, asking the kernel with `client`, and records it.
/// Returns the content object, the number of the version, and its place. A
/// repeat of a request that failed on its way ends what that began, since the
/// kernel answers each of its keys as before.
///
/// # Errors
///
/// Returns the failure of the kernel or of the database, or refuses the key
/// of another request.
pub(crate) async fn store<I: Copy + Display + FromStr>(
    (state, client): (&ApiState, &Client),
    authenticated: &Authenticated,
    once: &Once,
    (written, target): (Written<'_>, Target<I>),
) -> Result<((I, u32), Place), ApiError> {
    let organization = authenticated.organization();
    let kernel_key = |purpose: &str| once.kernel_key(organization, purpose);
    let key = kernel_key("question");
    let kind = written.kind();
    let has_root = matches!(target, Target::New(Some(_)));
    let (content, place) = match target {
        Target::New(root) => {
            let root = match root {
                Some(root) => root,
                None => {
                    client
                        .create_root(&[], &[], &kernel_key("question root"))
                        .await
                        .map_err(|error| kernel::failure(&error))?
                        .id
                }
            };
            (None, Place::new(root, written.identifier(&key)))
        }
        Target::NextVersion(content, place) => (Some(content), place),
    };
    let refusal = |error: &RequestError| {
        if has_root && error.is_refused_with(&ProblemCode::InvalidRequest) {
            no_root("/root")
        } else {
            kernel::document_refusal(error, &place.path)
        }
    };
    if let Written::Question(question) = written {
        let key = kernel_key("question module");
        store_module(client, &place.root, question, &key)
            .await
            .map_err(|error| refusal(&error))?;
    }
    let document = written.document(&place.identifier);
    let asked = async {
        let place = (&place.root, place.path.as_str());
        let kind = kind.of_kernel();
        match content {
            None => client.create_content(kind, place, document, &key).await,
            Some(content) => {
                let content = ResourceId::from(content.to_string());
                let next = (kind, &content, written.follows());
                client
                    .create_content_version(next, place, document, &key)
                    .await
            }
        }
    };
    let about = content.map_or_else(|| organization.to_string(), |content| content.to_string());
    let stored = unconfirmed::ask(
        state.pool(),
        organization,
        authenticated.staff_actor(),
        &key,
        &AuditRecord::new("content.write_unconfirmed", &about),
        asked,
    )
    .await?
    .map_err(|error| refusal(&error))?;
    let version = format!("{}/versions/{}", stored.id, stored.version);
    let stored: (I, u32) = named(&version)?;
    let stored = change_once(
        &state.database,
        organization,
        authenticated.actor(),
        Access::Scope(Scope::ContentWrite),
        once,
        async |transaction| {
            unconfirmed::delete(transaction, &key).await?;
            if let Some(set) = written.stored_set(stored.1, &place.identifier) {
                let section = stored.0.to_string();
                question_sets::insert(transaction, organization, &section, &set).await?;
            }
            let record = AuditRecord::new("content.write", &version);
            let event = Event {
                kind: EventType::ContentVersioned,
                resource: stored.0.to_string(),
                state: json!({
                    "kind": kind,
                    "qti_identifier": place.identifier,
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
    .await?;
    Ok((stored, place))
}

/// The version of a content object that `version`, written
/// `<content>/versions/<n>`, names, as the kernel answered or a stored
/// idempotency key holds it.
pub(in crate::content) fn named<I: FromStr>(version: &str) -> Result<(I, u32), ApiError> {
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
