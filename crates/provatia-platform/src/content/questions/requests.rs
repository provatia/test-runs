//! The members of a request that state a question or a passage, with where
//! it is stored or what it changes.

use provatia_api::{Members, member};
use provatia_authoring::members;
use provatia_authoring::questions::Question;
use provatia_authoring::questions::passage::Passage;
use serde::Serialize;
use utoipa::ToSchema;

use crate::api::problem::ApiError;
use crate::content::endpoints::version;
use crate::id::{ItemId, RootId, StimulusId};

/// A question to create.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct NewQuestion {
    /// The root to store it in, which holds the files its texts name, as
    /// the first of them was answered with; that of its passage or a root of
    /// its own when absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub(crate) root: Option<RootId>,
    /// The passage it is about, whose root holds it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub(crate) passage: Option<StimulusId>,
    /// The question.
    #[serde(flatten)]
    pub(crate) question: Question,
}

/// A change of a question.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ChangedQuestion {
    /// The number of the version it changes, as it was read.
    #[schema(minimum = 1)]
    pub(crate) version: u32,
    /// The question as changed, whole.
    #[serde(flatten)]
    pub(crate) question: Question,
}

/// A passage to create.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct NewPassage {
    /// The root to store it in, which holds the files its text names, as
    /// the first of them was answered with; a root of its own when absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub(crate) root: Option<RootId>,
    /// The passage.
    #[serde(flatten)]
    pub(crate) passage: Passage,
}

/// A change of a passage.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ChangedPassage {
    /// The number of the version it changes, as it was read.
    #[schema(minimum = 1)]
    pub(crate) version: u32,
    /// The passage as changed, whole.
    #[serde(flatten)]
    pub(crate) passage: Passage,
}

/// What a question that is not saved is previewed as.
#[derive(Debug)]
pub(crate) enum PreviewedQuestion {
    /// A question to create.
    New(NewQuestion),
    /// A change of the question of the item.
    Changed(ItemId, ChangedQuestion),
}

/// The question to create that `members` state.
pub(crate) fn new_question(members: &mut Members<ApiError>) -> Option<NewQuestion> {
    let root = members.optional("root", member::identifier::<RootId>);
    let passage = members.optional("passage", member::identifier::<StimulusId>);
    let question = members::question(members)?;
    Some(NewQuestion {
        root,
        passage,
        question,
    })
}

/// The change of a question that `members` state.
pub(crate) fn changed_question(members: &mut Members<ApiError>) -> Option<ChangedQuestion> {
    let version = members.required("version", version);
    let question = members::question(members)?;
    Some(ChangedQuestion {
        version: version?,
        question,
    })
}

/// The question to preview that `members` state: a change where they name
/// an item.
pub(crate) fn previewed_question(members: &mut Members<ApiError>) -> Option<PreviewedQuestion> {
    let mut is_change = false;
    let item = members.optional("item", |value| {
        is_change = true;
        member::identifier::<ItemId>(value)
    });
    if is_change {
        let changed = changed_question(members)?;
        Some(PreviewedQuestion::Changed(item?, changed))
    } else {
        new_question(members).map(PreviewedQuestion::New)
    }
}

/// The passage to create that `members` state.
pub(crate) fn new_passage(members: &mut Members<ApiError>) -> Option<NewPassage> {
    let root = members.optional("root", member::identifier::<RootId>);
    let passage = members::passage(members)?;
    Some(NewPassage { root, passage })
}

/// The change of a passage that `members` state.
pub(crate) fn changed_passage(members: &mut Members<ApiError>) -> Option<ChangedPassage> {
    let version = members.required("version", version);
    let passage = members::passage(members)?;
    Some(ChangedPassage {
        version: version?,
        passage,
    })
}
