//! What a question, a passage, a page of instructions of a template, a question
//! set, or a test whose questions were exchanged is stored as: its kind, its
//! place, and its document.

use std::fmt::Display;
use std::str::FromStr;

use provatia_api::fingerprint;
use provatia_authoring::questions::passage::Passage;
use provatia_authoring::questions::spoken::{MODULE, module_path};
use provatia_authoring::questions::{Answers, Question};
use provatia_kernel_client::{Client, PlacedItem, ProblemCode, RequestError, RootId};
use provatia_qti::Identifier;

use super::places::Place;
use crate::api::authenticated::Authenticated;
use crate::api::idempotency::Once;
use crate::api::kernel;
use crate::api::problem::ApiError;
use crate::content::ContentKind;
use crate::content::placing::GivenPoints;
use crate::content::question_sets::{self, QuestionSet, StoredSet};
use crate::content::storing::{self, Document, WRITE};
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
    /// with what it gives.
    QuestionSet(&'a QuestionSet, &'a [PlacedItem], &'a GivenPoints),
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
            points: points.most,
            answer_points: points.answer_points.clone(),
        })
    }
}

/// Stores in `root`, with `client` and under the idempotency key `key`, the
/// module that `question` loads, if any, which another question of the root
/// may have stored.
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

/// Stores the document of `written` at `target`, once for the request `once`
/// of `authenticated`, asking the kernel with `client`, and records it, as
/// [`storing::store`]. Returns the content object, the number of the version,
/// and its place.
///
/// # Errors
///
/// Returns the failure of the kernel or of the database, or refuses the key
/// of another request.
pub(crate) async fn store<I: Copy + Display + FromStr>(
    asked @ (_, client): (&ApiState, &Client),
    authenticated: &Authenticated,
    once: &Once,
    (written, target): (Written<'_>, Target<I>),
) -> Result<((I, u32), Place), ApiError> {
    let organization = authenticated.organization();
    let kernel_key = |purpose: &str| once.kernel_key(organization, purpose);
    let root_named_by = matches!(target, Target::New(Some(_))).then_some("/root");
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
            let identifier = written.identifier(&kernel_key("question"));
            (None, Place::new(root, identifier))
        }
        Target::NextVersion(content, place) => (Some(content), place),
    };
    if let Written::Question(question) = written {
        let key = kernel_key("question module");
        store_module(client, &place.root, question, &key)
            .await
            .map_err(|error| storing::refusal(&error, root_named_by, &place.path))?;
    }
    let document = Document {
        actions: WRITE,
        kind: written.kind(),
        of: content.map(|content| (content, written.follows())),
        root: &place.root,
        root_named_by,
        path: &place.path,
        qti_identifier: &place.identifier,
        xml: written.document(&place.identifier),
    };
    let keep = async |transaction: &mut _, (content, version): (I, u32)| {
        if let Some(set) = written.stored_set(version, &place.identifier) {
            let section = content.to_string();
            question_sets::insert(transaction, organization, &section, &set).await?;
        }
        Ok(())
    };
    let stored = storing::store(asked, authenticated, once, document, keep).await?;
    Ok((stored, place))
}
