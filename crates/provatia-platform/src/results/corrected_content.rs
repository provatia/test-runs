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
use crate::examinations::Examination;
use crate::id::{ExaminationId, OrganizationId};
use crate::kernel::descriptions::ItemVersion;
use crate::marking::corrected_ranges::{self, CorrectedOutcome};
use crate::state::ApiState;

/// How many versions stored since an examination the count of its release names
/// at most.
const NAMED: u16 = 100;

/// Something corrected since an examination: an item its test presents, or the
/// test, whose latest version a rescoring could score its results by, or an
/// item that is annulled in another examination.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct CorrectedContent {
    /// Its identifier in the kernel, with the prefix of its kind.
    id: String,
    /// Whether it is an item or the test.
    kind: CorrectedKind,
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
    /// empty where only other rules or labels did. Absent for an item.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    scoring: Option<Vec<CorrectedScoring>>,
    /// How many corrected items a rescoring with the version of the test puts
    /// in place too, since it holds their later versions. Absent for an item.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    items: Option<usize>,
    /// How many responses have a score by their marks or a correction outside
    /// the range that the version gives their outcome, by which a maximum
    /// mistyped shows. Absent where a rescoring with it would be refused, and
    /// of an item annulled elsewhere.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 0)]
    marks_out_of_range: Option<i64>,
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
            kind: CorrectedKind::Item,
            title: annulment.title,
            version: annulment.version,
            corrected_at: annulment.asked_at,
            corrected_by: annulment.annulled_by,
            scoring: None,
            items: None,
            marks_out_of_range: None,
            leaves_engine_score,
            differences: Vec::new(),
            annulled_in: Some(AnnulledIn {
                examination: annulment.examination,
                title: annulment.examination_title,
                reason: annulment.reason,
            }),
        }
    }
}

/// Something corrected since an examination and not in force there, as the
/// count of its release names it.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct NotTakenOver {
    /// Its identifier in the kernel, with the prefix of its kind.
    id: String,
    /// Whether it is an item or the test.
    kind: CorrectedKind,
    /// Its title, for a request with `content:read`; that of an annulled item
    /// for one with `results:release` too.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    title: Option<String>,
    /// Whether it is an item annulled in another examination, and not one
    /// corrected.
    annulled: bool,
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
    /// What a later version differs in.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum ContentDifferenceKind("a kind of difference", "What a later version differs in.") {
        /// Of a test: the items a part or section names.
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
        /// Of an item: a passage its test does not hold.
        Passage = "passage",
        /// Of an item: the most points it gives, which its test counts. It goes
        /// with a version of the test that holds it.
        Points = "points",
        /// A version the kernel does not deliver, or not in this test.
        Content = "content",
    }
}

impl CorrectedKind {
    /// What the kernel calls `kind`.
    fn of(kind: kernel_client::CorrectedKind) -> Self {
        if kind == kernel_client::CorrectedKind::Test {
            Self::Test
        } else {
            Self::Item
        }
    }
}

impl NotTakenOver {
    /// Whether it is a later version of `item`.
    pub(super) fn corrects(&self, item: &ItemId) -> bool {
        !self.annulled && self.id == item.as_str()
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
    description = "Each item that the test of a published or closed examination presents whose latest version is later \
                   than the one that scores it there and has another document, and the test where the scoring of its \
                   latest version differs from the one in force; the latest stored first, a page at a time. Each has \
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
    let out_of_range = count_out_of_range(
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
    let annulled = (annulled.into_iter())
        .map(|annulment| CorrectedContent::annulled(annulment, is_engine_scored));
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let stored: Vec<String> = corrected.data.iter().flat_map(stored_as).collect();
    let storers = list_storers(&mut transaction, &stored).await?;
    transaction.commit().await?;
    let later = corrected
        .data
        .into_iter()
        .zip(0..)
        .map(|(content, place)| CorrectedContent {
            corrected_by: stored_as(&content)
                .iter()
                .find_map(|resource| storers.get(resource))
                .cloned()
                .flatten(),
            id: content.id.to_string(),
            kind: CorrectedKind::of(content.kind),
            leaves_engine_score: is_engine_scored
                && (content.items.as_ref()).is_none_or(|items| !items.is_empty()),
            title: content.title,
            version: content.version,
            corrected_at: content.created_at,
            scoring: (content.scoring)
                .map(|parts| parts.into_iter().map(CorrectedScoring::from).collect()),
            items: content.items.map(|items| items.len()),
            marks_out_of_range: content
                .differences
                .is_empty()
                .then(|| out_of_range.get(&place).copied().unwrap_or(0)),
            differences: content
                .differences
                .into_iter()
                .map(|difference| ContentDifference {
                    kind: difference.kind.into(),
                    place: difference.place,
                })
                .collect(),
            annulled_in: None,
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
        kind: CorrectedKind::Item,
        title: Some(annulment.title),
        annulled: true,
    });
    let later = corrected.data.into_iter().map(|content| NotTakenOver {
        id: content.id.to_string(),
        kind: CorrectedKind::of(content.kind),
        title: Some(content.title),
        annulled: false,
    });
    let mut met = HashSet::new();
    Ok(annulled
        .chain(later)
        .filter(|content| met.insert(content.id.clone()))
        .collect())
}

/// Whether a later version of `item` than the one that scores it in `delivery`
/// is stored, with another document, as `client` reads it: none where the
/// delivery was deleted since.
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
        if (page.data.iter()).any(|content| content.id.to_string() == item.as_str()) {
            return Ok(true);
        }
        cursor = page.next_cursor;
        if cursor.is_none() {
            return Ok(false);
        }
    }
}

/// Of each place of `corrected` whose version a rescoring of `examination`, of
/// `organization`, could take, how many responses have a score outside the
/// range that it gives their outcome; nothing of one without.
async fn count_out_of_range(
    state: &ApiState,
    client: &Client,
    (organization, examination): (OrganizationId, &Examination),
    corrected: &[kernel_client::CorrectedContent],
) -> Result<HashMap<i32, i64>, ApiError> {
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
                        declared,
                    }),
            );
        }
    }
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let marking = (examination.id, examination.settings.marking);
    let counts = corrected_ranges::count_outside(&mut transaction, marking, &outcomes).await?;
    transaction.commit().await?;
    Ok(counts)
}

/// Of each of `resources`, content versions and roots, that the audit trail
/// says was stored, the name of the staff member who stored it, if one did
/// who is not removed.
async fn list_storers(
    transaction: &mut PgConnection,
    resources: &[String],
) -> Result<HashMap<String, Option<String>>, sqlx::Error> {
    let stored: Vec<(String, Option<String>)> = sqlx::query_as(
        "SELECT record.resource, member.display_name FROM audit_records AS record
         LEFT JOIN staff_members AS member
           ON member.organization_id = record.organization_id
          AND member.staff_member_id = record.actor_id AND record.actor = 'staff_member'
         WHERE record.resource = ANY($1)
           AND record.action IN ('content.write', 'content.assemble', 'content.import')",
    )
    .bind(resources)
    .fetch_all(transaction)
    .await?;
    Ok(stored.into_iter().collect())
}
