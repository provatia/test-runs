//! What was corrected since an examination: the versions stored since of the
//! items its test presents and of the test, as the kernel lists them for its
//! delivery, each with who stored it; and the items annulled in another
//! examination ([`annulled_elsewhere`]).

use std::collections::{HashMap, HashSet};

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use provatia_api::{Page, PageQuery};
use provatia_kernel_client::{
    self as kernel_client, Client, Cursor, DeliveryId, ItemId, ListQuery,
};
use serde::Serialize;
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::annulled_elsewhere::{self, AnnulledElsewhere};
use super::endpoints::published_or_closed;
use super::outcomes;
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::kernel;
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, KernelProblems};
use crate::database::organization_transaction;
use crate::examinations::{Examination, ExaminationState};
use crate::id::{ExaminationId, OrganizationId};
use crate::kernel::descriptions::ItemVersion;
use crate::marking::corrected_ranges::{self, CorrectedOutcome, OtherRange};
use crate::marking::outcome_values::ValueRange;
use crate::records;
use crate::state::ApiState;

/// How many versions stored since an examination the count of its release names
/// at most.
const NAMED: u16 = 100;

/// Something corrected since an examination: an item its test presents, or the
/// test, whose latest version a rescoring could score its results by; an item
/// that is annulled in another examination; or, while the examination is open,
/// a passage or a question set that whoever starts next is presented as it was.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct CorrectedContent {
    /// Its identifier in the kernel, with the prefix of its kind.
    id: String,
    /// What it is.
    kind: ChangedKind,
    /// The title of the version.
    title: String,
    /// The number of its latest version, and of one annulled elsewhere that of
    /// the version that scores this examination.
    #[schema(minimum = 1)]
    version: u32,
    /// When the version was stored, or the item annulled.
    #[serde(with = "time::serde::rfc3339")]
    corrected_at: OffsetDateTime,
    /// The name of the staff member who stored or annulled it; absent when a
    /// platform credential or the operator did, and once the staff member is
    /// removed.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    corrected_by: Option<String>,
    /// What of the test's scoring changed, of the parts that have a name:
    /// empty where only other rules or labels did. Absent where none did, and
    /// but for the test.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    scoring: Option<Vec<CorrectedScoring>>,
    /// What of the item is another than in the version that scores it: empty
    /// where nothing is that a candidate reads or that scores, as its title.
    /// Absent but for a later version of an item that the kernel delivers.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    changes: Option<Vec<ChangedPart>>,
    /// The number of the earlier version that it is again, of a test by its
    /// own document. Absent where it is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 1)]
    restored_version: Option<u32>,
    /// The rescoring that replaced a version like it, which scored the
    /// examination until then, the last of several. Absent where none did, and
    /// but for a later version of an item or the test.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    taken_back: Option<TakenBack>,
    /// Whether the item is annulled in this examination, so that everyone
    /// given it has its points, which a rescoring with the version takes back.
    /// Absent but for a later version of an item.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    annulled_here: Option<bool>,
    /// The corrected items that a rescoring with the version of the test puts
    /// in place too, since it holds their later versions. Absent but for the
    /// test.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    items: Option<Vec<CorrectedItem>>,
    /// The title of each corrected passage that the version of the test holds,
    /// which whoever starts after a rescoring with it is presented: none of a
    /// closed examination. Absent but for the test.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    passages: Option<Vec<String>>,
    /// Whether the version of the test shows another picture, sound, or
    /// stylesheet in its own instructions and feedback, or in those of its
    /// sections, which whoever starts after a rescoring with it is presented.
    /// Absent but for the test.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    other_files: Option<bool>,
    /// The marks that count and that the version gives other ranges than they
    /// were given in, so that a rescoring with it has their responses marked
    /// again. Absent where a rescoring with it would be refused, and of an item
    /// annulled elsewhere.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    marks_in_other_ranges: Option<Vec<MarksInOtherRange>>,
    /// Whether it corrects an item, and a CAT engine computes a score of the
    /// test, such as an ability, which a rescoring leaves as it was.
    leaves_engine_score: bool,
    /// What a rescoring with the version would be refused for: empty where
    /// the kernel would accept it, and of an item annulled elsewhere.
    differences: Vec<ContentDifference>,
    /// Of an item annulled elsewhere, where and why.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    annulled_in: Option<AnnulledIn>,
}

/// The marks that were given an outcome of an item in one range, where a
/// corrected version gives it another.
#[derive(Debug, Serialize, ToSchema)]
struct MarksInOtherRange {
    /// The title of the item, as the candidates were given it.
    item: String,
    /// The outcome's identifier.
    outcome: String,
    /// How many responses have such a mark.
    #[schema(minimum = 1)]
    responses: i64,
    /// The range that the marks were given in.
    given: ValueRange,
    /// The range that the version gives.
    gives: ValueRange,
}

impl From<OtherRange> for MarksInOtherRange {
    fn from(other: OtherRange) -> Self {
        Self {
            item: other.title,
            outcome: other.outcome,
            responses: other.responses,
            given: other.given,
            gives: other.gives,
        }
    }
}

/// A corrected item that a version of the test holds.
#[derive(Debug, Serialize, ToSchema)]
struct CorrectedItem {
    /// Its identifier in the kernel, with the prefix of its kind.
    id: String,
    /// The title of the version.
    title: String,
    /// The number of the version that the test holds.
    #[schema(minimum = 1)]
    version: u32,
    /// What of it is another than in the version that scores the examination,
    /// as of an item that is listed itself. Absent where the kernel does not
    /// deliver the version.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    changes: Option<Vec<ChangedPart>>,
    /// The number of the earlier version that it is again. Absent where it is
    /// none.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 1)]
    restored_version: Option<u32>,
    /// Whether a version like it scored the examination until a rescoring
    /// replaced that.
    was_replaced: bool,
}

/// A rescoring of the examination that put another version in the place of
/// one. Each member is absent where another client of the kernel asked for it.
#[derive(Debug, Clone, Default, Serialize, ToSchema, sqlx::FromRow)]
struct TakenBack {
    /// When it was asked for.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(required = false, nullable = false)]
    asked_at: Option<OffsetDateTime>,
    /// The name of the staff member who asked for it; absent also when a
    /// platform credential did, and once the staff member is removed.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    asked_by: Option<String>,
    /// Why, as they wrote it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    reason: Option<String>,
}

/// Another examination in which an item is annulled.
#[derive(Debug, Serialize, ToSchema)]
struct AnnulledIn {
    /// The examination.
    examination: ExaminationId,
    /// Its title.
    title: String,
    /// Why, as whoever annulled the item wrote it.
    reason: String,
}

impl CorrectedContent {
    /// The item that `annulment` is of; `leaves_engine_score` as the member.
    fn annulled(annulment: AnnulledElsewhere, leaves_engine_score: bool) -> Self {
        Self {
            id: annulment.item.to_string(),
            kind: ChangedKind::Item,
            title: annulment.title,
            version: annulment.version,
            corrected_at: annulment.asked_at,
            corrected_by: annulment.annulled_by,
            scoring: None,
            changes: None,
            restored_version: None,
            taken_back: None,
            annulled_here: None,
            items: None,
            passages: None,
            other_files: None,
            marks_in_other_ranges: None,
            leaves_engine_score,
            differences: Vec::new(),
            annulled_in: Some(AnnulledIn {
                examination: annulment.examination,
                title: annulment.examination_title,
                reason: annulment.reason,
            }),
        }
    }

    /// `content`, stored by `corrected_by`, a version like which was
    /// `taken_back`, with the marks given in `other_ranges` than its own, of an
    /// examination that is open or not, and scored by a CAT engine or not.
    fn later(
        content: kernel_client::CorrectedContent,
        (corrected_by, taken_back): (Option<String>, Option<TakenBack>),
        other_ranges: Vec<OtherRange>,
        (is_open, is_engine_scored): (bool, bool),
    ) -> Self {
        let holds_items = content.items.iter().flatten().next().is_some();
        let corrects_item = content.kind == kernel_client::CorrectedKind::Item || holds_items;
        Self {
            id: content.id.to_string(),
            kind: content.kind.into(),
            title: content.title,
            version: content.version,
            corrected_at: content.created_at,
            corrected_by,
            scoring: (content.scoring)
                .map(|parts| parts.into_iter().map(CorrectedScoring::from).collect()),
            changes: content.changes.map(changes_of),
            restored_version: content.restored_version,
            taken_back,
            annulled_here: content.annulled,
            items: content.items.map(|items| {
                let held = items.into_iter().map(|held| CorrectedItem {
                    id: held.item.to_string(),
                    title: held.title,
                    version: held.version,
                    changes: held.changes.map(changes_of),
                    restored_version: held.restored_version,
                    was_replaced: held.replaced_by.is_some(),
                });
                held.collect()
            }),
            passages: content.stimuli.map(|stimuli| {
                let read = stimuli.into_iter().filter(|_| is_open);
                read.map(|held| held.title).collect()
            }),
            other_files: content.other_files,
            marks_in_other_ranges: content.differences.is_empty().then(|| {
                let other = other_ranges.into_iter().map(MarksInOtherRange::from);
                other.collect()
            }),
            leaves_engine_score: is_engine_scored && corrects_item,
            differences: (content.differences.into_iter())
                .map(|difference| ContentDifference {
                    kind: difference.kind.into(),
                    place: difference.place,
                })
                .collect(),
            annulled_in: None,
        }
    }
}

/// `changes`, as the platform names them.
fn changes_of(changes: Vec<kernel_client::ChangedPart>) -> Vec<ChangedPart> {
    changes.into_iter().map(ChangedPart::from).collect()
}

/// Whether something of `content` is another that a candidate reads or that
/// scores, and not its title alone.
fn changes_something(content: &kernel_client::CorrectedContent) -> bool {
    (content.changes.as_ref()).is_none_or(|changes| !changes.is_empty())
}

/// Something corrected since an examination and not in force there, as the
/// count of its release names it.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct NotTakenOver {
    /// Its identifier in the kernel, with the prefix of its kind.
    id: String,
    /// What it is: the test where its scoring was corrected.
    kind: ChangedKind,
    /// Its title, for a request with `content:read`; that of an annulled item
    /// for one with `results:release` too.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    title: Option<String>,
    /// Whether it is an item annulled in another examination, and not one
    /// corrected.
    annulled: bool,
    /// Whether its latest version is an earlier one again, and no correction.
    restored: bool,
    /// Whether a version like the latest scored the examination until a
    /// rescoring replaced that.
    was_replaced: bool,
}

/// Something of a later version that keeps a rescoring from taking it.
#[derive(Debug, Serialize, ToSchema)]
struct ContentDifference {
    /// What differs.
    kind: ContentDifferenceKind,
    /// The title of the test part, section, or item it differs in, or the
    /// label of the outcome; absent for the whole test, and for what else of
    /// an item differs.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    place: Option<String>,
}

provatia_api::named_values! {
    /// Of what a corrected version is.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(super) enum CorrectedKind("a kind of corrected content", "Of what a corrected version is.") {
        /// An item the examination's test presents.
        Item = "item",
        /// The examination's test.
        Test = "test",
    }
}

provatia_api::named_values! {
    /// Of what a version stored since an examination is.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum ChangedKind("a kind of changed content", "Of what a version stored since an examination is.") {
        /// An item the examination's test presents.
        Item = "item",
        /// The examination's test.
        Test = "test",
        /// A passage the examination's test presents.
        Stimulus = "stimulus",
        /// A question set of the examination's test, which refers to other
        /// questions since.
        Section = "section",
    }
}

provatia_api::named_values! {
    /// A part of a test's scoring that has a name.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum CorrectedScoring("a part of a test's scoring", "A part of a test's scoring.") {
        /// The lookup table of an outcome.
        ConversionTable = "conversion_table",
        /// What an outcome counts as passed from, by its mastery value or by a
        /// rule that sets an outcome of base type `boolean`.
        PassMark = "pass_mark",
        /// The weight of an item.
        Weight = "weight",
    }
}

provatia_api::named_values! {
    /// A part of an item that is another in a later version.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum ChangedPart("a part of an item", "A part of an item that is another in a later version.") {
        /// Its right answer.
        Key = "key",
        /// Another rule of its scoring, such as the points of an answer or
        /// what a wrong one costs.
        Scoring = "scoring",
        /// What a candidate reads or chooses from before an explanation: its
        /// text, its options, their order, a limit, or which passage it is
        /// about.
        Text = "text",
        /// A picture, sound, stylesheet, or module given with it.
        Files = "files",
        /// Its explanation, with what that shows.
        Explanation = "explanation",
        /// What markers alone read.
        Guide = "guide",
    }
}

provatia_api::named_values! {
    /// What a later version differs in.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum ContentDifferenceKind("a kind of difference", "What a later version differs in.") {
        /// Of a test: the items a part or section names. Of a question set: its
        /// items.
        Questions = "questions",
        /// Of a test: the parts and sections, their order, or how a candidate
        /// goes through them.
        Arrangement = "arrangement",
        /// Of a test: a time limit.
        TimeLimit = "time_limit",
        /// Of a test: a text of a part or section, or how one is presented.
        Text = "text",
        /// Of a test or an item: an outcome the version does not declare.
        OutcomeMissing = "outcome_missing",
        /// Of a test or an item: an outcome the version declares otherwise.
        OutcomeKind = "outcome_kind",
        /// Of an item: its responses.
        Responses = "responses",
        /// Of an item: the scores a person gives.
        Marks = "marks",
        /// Of an item: a passage its test does not hold. Of a passage: itself.
        /// It goes with a version of the test that holds it.
        Passage = "passage",
        /// Of an item: the most points it gives, which its test counts. It goes
        /// with a version of the test that holds it.
        Points = "points",
        /// Of an item: an option that is right or gives points, and that
        /// somebody's question does not have.
        ChoiceMissing = "choice_missing",
        /// A version the kernel does not deliver, or not in this test.
        Content = "content",
    }
}

impl From<kernel_client::CorrectedKind> for ChangedKind {
    fn from(kind: kernel_client::CorrectedKind) -> Self {
        match kind {
            kernel_client::CorrectedKind::Item => Self::Item,
            kernel_client::CorrectedKind::Test => Self::Test,
            kernel_client::CorrectedKind::Stimulus => Self::Stimulus,
            kernel_client::CorrectedKind::Section => Self::Section,
        }
    }
}

impl NotTakenOver {
    /// Whether it is a later version of `item`, and none that is an earlier one
    /// again.
    pub(super) fn corrects(&self, item: &ItemId) -> bool {
        !self.annulled && !self.restored && self.id == item.as_str()
    }

    /// What is told of it to who reads no content: a title that the examination
    /// presents where they read its answers, and not that of a later version.
    pub(crate) fn without_content(self, reads_answers: bool) -> Self {
        Self {
            title: self.title.filter(|_| self.annulled && reads_answers),
            ..self
        }
    }
}

impl From<kernel_client::CorrectedScoring> for CorrectedScoring {
    fn from(part: kernel_client::CorrectedScoring) -> Self {
        match part {
            kernel_client::CorrectedScoring::ConversionTable => Self::ConversionTable,
            kernel_client::CorrectedScoring::PassMark => Self::PassMark,
            kernel_client::CorrectedScoring::Weight => Self::Weight,
        }
    }
}

impl From<kernel_client::ChangedPart> for ChangedPart {
    fn from(part: kernel_client::ChangedPart) -> Self {
        match part {
            kernel_client::ChangedPart::Key => Self::Key,
            kernel_client::ChangedPart::Scoring => Self::Scoring,
            kernel_client::ChangedPart::Text => Self::Text,
            kernel_client::ChangedPart::Files => Self::Files,
            kernel_client::ChangedPart::Explanation => Self::Explanation,
            kernel_client::ChangedPart::Guide => Self::Guide,
        }
    }
}

impl From<kernel_client::ContentDifferenceKind> for ContentDifferenceKind {
    fn from(kind: kernel_client::ContentDifferenceKind) -> Self {
        use kernel_client::ContentDifferenceKind as Kind;
        match kind {
            Kind::Questions => Self::Questions,
            Kind::Arrangement => Self::Arrangement,
            Kind::TimeLimit => Self::TimeLimit,
            Kind::Text => Self::Text,
            Kind::OutcomeMissing => Self::OutcomeMissing,
            Kind::OutcomeKind => Self::OutcomeKind,
            Kind::Responses => Self::Responses,
            Kind::Marks => Self::Marks,
            Kind::Passage => Self::Passage,
            Kind::Points => Self::Points,
            Kind::ChoiceMissing => Self::ChoiceMissing,
            Kind::Content => Self::Content,
        }
    }
}

#[utoipa::path(
    get,
    path = "/examinations/{examination}/corrected-content",
    operation_id = "list_corrected_content",
    tag = "results",
    summary = "List what was corrected since an examination",
    description = "Each item that the test of a published or closed examination presents whose latest version corrects \
                   the one that scores it there, by its document or by a file that it shows, and the test where the scoring of its \
                   latest version differs from the one in force; the latest stored first, a page at a time. Of a \
                   published examination, also what whoever starts next is presented as it was: the test where its \
                   latest version holds a corrected passage or shows another file in its instructions, a passage that no version of the test holds as it was \
                   corrected, and a question set that refers to other questions since. An item says what of it is another, and an item and the \
                   test which earlier version they are again. Each has \
                   what a rescoring of the examination with that version would be refused for. Before them the first \
                   page holds, beside its `limit`, each item that is annulled in another examination, in a version no \
                   earlier than the one that scores this examination, and not annulled here, the last annulled first.",
    params(("examination" = ExaminationId, Path, description = "The examination"), PageQuery),
    responses(
        (status = 200, description = "A page of the corrected content", body = Page<CorrectedContent>),
        (status = 409, description = "The examination is a draft: `examination_not_published`"),
        KernelProblems,
    ),
    security(("staff_session" = ["results:write"]), ("platform_credential" = ["results:write"])),
)]
pub(crate) async fn list(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(examination): PathId<ExaminationId>,
    page: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Page<CorrectedContent>>, ApiError> {
    let page = page?.0.validate()?;
    let organization = authenticated.organization();
    let read = (examination, Scope::ResultsWrite);
    let (mut transaction, examination, delivery) =
        published_or_closed(&state, organization, authenticated.actor(), read).await?;
    let client = kernel::client_in(&state, &mut transaction, organization).await?;
    transaction.commit().await?;
    let cursor = page.cursor().map(Cursor::from);
    let query = ListQuery {
        limit: Some(page.limit()),
        cursor: cursor.as_ref(),
    };
    let corrected = client.list_corrected_content(&delivery, &query).await;
    // A delivery deleted since is scored by nothing.
    let Some(corrected) = kernel::if_held(corrected)? else {
        return Ok(Json(Page {
            data: Vec::new(),
            next_cursor: None,
        }));
    };
    let stored_as = |content: &kernel_client::CorrectedContent| {
        let version = format!("{}/versions/{}", content.id, content.version);
        [version, content.root.to_string()]
    };
    let mut other_ranges = list_other_ranges(
        &state,
        &client,
        (organization, &examination),
        &corrected.data,
    )
    .await?;
    let is_engine_scored =
        outcomes::are_from_an_engine(&state, &client, organization, &examination).await?;
    let annulled = if page.cursor().is_none() {
        list_annulled(&state, &client, organization, &examination).await?
    } else {
        Vec::new()
    };
    let is_open = examination.state == ExaminationState::Published;
    let annulled = (annulled.into_iter())
        .map(|annulment| CorrectedContent::annulled(annulment, is_engine_scored));
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let stored: Vec<String> = corrected.data.iter().flat_map(stored_as).collect();
    let storers = records::list_storers(&mut transaction, &stored).await?;
    let replaced: Vec<u32> = (corrected.data.iter())
        .filter_map(|content| content.replaced_by)
        .collect();
    let taken_back = list_taken_back(&mut transaction, examination.id, &replaced).await?;
    transaction.commit().await?;
    let later = corrected.data.into_iter().zip(0..).map(|(content, place)| {
        let by = (stored_as(&content).iter()).find_map(|resource| storers.get(resource));
        let by = by.cloned().flatten();
        let other_ranges = other_ranges.remove(&place).unwrap_or_default();
        let taken_back = content.replaced_by.map(|number| {
            let asked = taken_back.get(&number);
            asked.cloned().unwrap_or_default()
        });
        let told = (by, taken_back);
        CorrectedContent::later(content, told, other_ranges, (is_open, is_engine_scored))
    });
    Ok(Json(Page {
        data: annulled.chain(later).collect(),
        next_cursor: corrected
            .next_cursor
            .map(|cursor| cursor.as_str().to_owned()),
    }))
}

/// The items of the test of `examination`, of `organization`, annulled in
/// another, each by its last annulment, as [`annulled_elsewhere::list`] reads
/// them with `client`.
async fn list_annulled(
    state: &ApiState,
    client: &Client,
    organization: OrganizationId,
    examination: &Examination,
) -> Result<Vec<AnnulledElsewhere>, ApiError> {
    let held = annulled_elsewhere::held_items(client, examination).await?;
    let listed = annulled_elsewhere::list(state, client, organization, examination, &held);
    let mut annulments = listed.await?;
    let mut met = HashSet::new();
    annulments.retain(|annulment| met.insert(annulment.item.clone()));
    Ok(annulments)
}

/// What was corrected since `examination`, of `organization`, or annulled in
/// another, and is not in force there, each once: the items annulled, and then
/// the [`NAMED`] others stored last.
pub(crate) async fn list_not_taken_over(
    state: &ApiState,
    organization: OrganizationId,
    examination: &Examination,
) -> Result<Vec<NotTakenOver>, ApiError> {
    let Some(delivery) = &examination.delivery else {
        return Ok(Vec::new());
    };
    let client = kernel::client(state, organization).await?;
    let query = ListQuery {
        limit: Some(NAMED),
        cursor: None,
    };
    let corrected = async {
        let corrected = client.list_corrected_content(delivery, &query).await;
        corrected.map_err(|error| kernel::failure(&error))
    };
    let annulled = list_annulled(state, &client, organization, examination);
    let (annulled, corrected) = tokio::try_join!(annulled, corrected)?;
    let annulled = annulled.into_iter().map(|annulment| NotTakenOver {
        id: annulment.item.to_string(),
        kind: ChangedKind::Item,
        title: Some(annulment.title),
        annulled: true,
        restored: false,
        was_replaced: false,
    });
    let later = corrected.data.into_iter().flat_map(|content| {
        let kind = ChangedKind::from(content.kind);
        let scores = kind != ChangedKind::Test || content.scoring.is_some();
        // Of an annulled item everyone has the points, which it would take back.
        let corrects = changes_something(&content) && content.annulled != Some(true);
        let itself = (scores && corrects).then(|| NotTakenOver {
            id: content.id.to_string(),
            kind,
            title: Some(content.title),
            annulled: false,
            restored: content.restored_version.is_some(),
            was_replaced: content.replaced_by.is_some(),
        });
        let held = content.stimuli.into_iter().flatten();
        // Nobody starts a closed one, and reads the passage.
        let held = held.filter(|_| examination.state == ExaminationState::Published);
        itself.into_iter().chain(held.map(|held| NotTakenOver {
            id: held.stimulus.to_string(),
            kind: ChangedKind::Stimulus,
            title: Some(held.title),
            annulled: false,
            restored: held.restored_version.is_some(),
            was_replaced: false,
        }))
    });
    let mut met = HashSet::new();
    Ok(annulled
        .chain(later)
        .filter(|content| met.insert(content.id.clone()))
        .collect())
}

/// Whether a version of `item` that corrects the one that scores it in
/// `delivery` is stored, and is no earlier one again, as `client` reads it:
/// none where the delivery was deleted since.
pub(super) async fn is_corrected(
    client: &Client,
    delivery: &DeliveryId,
    item: &ItemId,
) -> Result<bool, ApiError> {
    let mut cursor = None;
    loop {
        let query = ListQuery {
            limit: None,
            cursor: cursor.as_ref(),
        };
        let page = client.list_corrected_content(delivery, &query).await;
        let Some(page) = kernel::if_held(page)? else {
            return Ok(false);
        };
        let is_of = |content: &kernel_client::CorrectedContent| {
            content.id.to_string() == item.as_str()
                && content.restored_version.is_none()
                && changes_something(content)
        };
        if page.data.iter().any(is_of) {
            return Ok(true);
        }
        cursor = page.next_cursor;
        if cursor.is_none() {
            return Ok(false);
        }
    }
}

/// Of each place of `corrected` whose version a rescoring of `examination`, of
/// `organization`, could take, the marks given in another range than it gives
/// their outcome; nothing of one without.
async fn list_other_ranges(
    state: &ApiState,
    client: &Client,
    (organization, examination): (OrganizationId, &Examination),
    corrected: &[kernel_client::CorrectedContent],
) -> Result<HashMap<i32, Vec<OtherRange>>, ApiError> {
    let versions: Vec<(i32, ItemVersion)> = (0..)
        .zip(corrected)
        .filter(|(_, content)| content.differences.is_empty())
        .flat_map(|(place, content)| {
            let itself = (content.kind == kernel_client::CorrectedKind::Item)
                .then(|| (ItemId::from(content.id.to_string()), content.version));
            let held = content.items.iter().flatten();
            itself
                .into_iter()
                .chain(held.map(|held| (held.item.clone(), held.version)))
                .map(move |version| (place, version))
        })
        .collect();
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let is_marked = corrected_ranges::is_marked(&mut transaction, examination.id).await?;
    transaction.commit().await?;
    if versions.is_empty() || !is_marked {
        return Ok(HashMap::new());
    }
    let failed = |error| kernel::failure(&error);
    let (test, test_version) = examination.settings.tested();
    let held = client.get_content_as_of(&test, test_version);
    let held = held.await.map_err(failed)?.items.unwrap_or_default();
    let of_versions = versions.iter().map(|(_, version)| version.clone());
    let described = (state.descriptions).of_items(client, organization, of_versions);
    let described = described.await.map_err(failed)?;
    let mut outcomes = Vec::new();
    for (place, version) in &versions {
        for pinned in held.iter().filter(|pinned| pinned.item == version.0) {
            outcomes.extend(
                described[version]
                    .outcomes
                    .iter()
                    .map(|declared| CorrectedOutcome {
                        place: *place,
                        reference: &pinned.reference,
                        identifier: declared.identifier.as_str(),
                        range: declared.into(),
                    }),
            );
        }
    }
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let others = corrected_ranges::list_other(&mut transaction, examination.id, &outcomes).await?;
    transaction.commit().await?;
    Ok(others)
}

/// The rescorings of `examination` that the kernel accepted as its `numbers`,
/// by these: none that another client of the kernel asked for.
async fn list_taken_back(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    numbers: &[u32],
) -> Result<HashMap<u32, TakenBack>, sqlx::Error> {
    let asked: Vec<NumberedRescoring> = sqlx::query_as(
        "SELECT asked.number, asked.asked_at, asked.reason, member.display_name AS asked_by
         FROM rescorings AS asked
         LEFT JOIN staff_members AS member
           ON member.organization_id = asked.organization_id
          AND member.staff_member_id = asked.actor_id AND asked.actor = 'staff_member'
         WHERE asked.examination_id = $1 AND asked.number = ANY($2::bigint[])",
    )
    .bind(examination)
    .bind(numbers.iter().copied().map(i64::from).collect::<Vec<_>>())
    .fetch_all(transaction)
    .await?;
    Ok(asked
        .into_iter()
        .map(|asked| (asked.number, asked.rescoring))
        .collect())
}

/// A rescoring of an examination by its place among those that the kernel
/// accepted for its delivery.
#[derive(sqlx::FromRow)]
struct NumberedRescoring {
    #[sqlx(try_from = "i32")]
    number: u32,
    #[sqlx(flatten)]
    rescoring: TakenBack,
}
