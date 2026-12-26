//! What was corrected since an examination: the versions stored since of the
//! items its test presents and of the test, as the kernel lists them for its
//! delivery, each with who stored it.

use std::collections::HashMap;

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use provatia_api::{Page, PageQuery};
use provatia_kernel_client::{self as kernel_client, Client, Cursor, ItemId, ListQuery};
use serde::Serialize;
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::endpoints::published_or_closed;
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

/// Something corrected since an examination: an item its test presents, or the
/// test, whose latest version a rescoring could score its results by.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct CorrectedContent {
    /// Its identifier in the kernel, with the prefix of its kind.
    id: String,
    /// Whether it is an item or the test.
    kind: CorrectedKind,
    /// The title of the version.
    title: String,
    /// The number of its latest version.
    #[schema(minimum = 1)]
    version: u32,
    /// When the version was stored.
    #[serde(with = "time::serde::rfc3339")]
    corrected_at: OffsetDateTime,
    /// The name of the staff member who stored it; absent when a platform
    /// credential or the operator did, and once the staff member is removed.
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
    /// mistyped shows. Absent where a rescoring with it would be refused.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 0)]
    marks_out_of_range: Option<i64>,
    /// What a rescoring with the version would be refused for: empty where
    /// the kernel would accept it.
    differences: Vec<ContentDifference>,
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
    enum CorrectedScoring(
        "a part of a test's scoring",
        "A part of a test's scoring: the lookup table of an outcome; what an outcome counts as passed from, by its \
         mastery value or by a rule that sets an outcome of base type `boolean`; or the weight of an item."
    ) {
        /// The lookup table of an outcome.
        ConversionTable = "conversion_table",
        /// What an outcome counts as passed from.
        PassMark = "pass_mark",
        /// The weight of an item.
        Weight = "weight",
    }
}

provatia_api::named_values! {
    /// What a later version differs in.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum ContentDifferenceKind(
        "a kind of difference",
        "What a later version differs in. Of a test: the questions, the arrangement, the time limit, or the text of a \
         part or section. Of an item: its responses, the scores a person gives, or a passage its test does not hold. Of \
         either: an outcome that is missing or declared otherwise. `points` is an item worth other points than the test \
         counts, which goes with a version of the test that holds it. `content` is a version the kernel does not \
         deliver, or not in this test."
    ) {
        /// The items a test part or section names.
        Questions = "questions",
        /// The parts and sections, their order, or how a candidate goes
        /// through them.
        Arrangement = "arrangement",
        /// A time limit.
        TimeLimit = "time_limit",
        /// A text, or how one is presented.
        Text = "text",
        /// An outcome the version does not declare.
        OutcomeMissing = "outcome_missing",
        /// An outcome the version declares otherwise.
        OutcomeKind = "outcome_kind",
        /// The responses of an item.
        Responses = "responses",
        /// The scores of an item that a person gives.
        Marks = "marks",
        /// A passage the test does not hold.
        Passage = "passage",
        /// The most points an item gives, which its test counts.
        Points = "points",
        /// A version the kernel does not deliver.
        Content = "content",
    }
}

impl CorrectedScoring {
    /// The part as the kernel's client names it, or `None` for one this
    /// version of the assessment platform has no name for.
    const fn from_kernel(part: kernel_client::CorrectedScoring) -> Option<Self> {
        match part {
            kernel_client::CorrectedScoring::ConversionTable => Some(Self::ConversionTable),
            kernel_client::CorrectedScoring::PassMark => Some(Self::PassMark),
            kernel_client::CorrectedScoring::Weight => Some(Self::Weight),
            _ => None,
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
            _ => Self::Content,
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
                   what a rescoring of the examination with that version would be refused for.",
    params(("examination" = ExaminationId, Path, description = "The examination"), PageQuery),
    responses(
        (status = 200, description = "A page of the corrected content", body = Page<CorrectedContent>),
        (status = 409, description = "The examination is a draft: `examination_not_published`"),
        (status = 422, description = "The limit or the cursor is invalid: `invalid_request`"),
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
    let corrected = client
        .list_corrected_content(&delivery, &query)
        .await
        .map_err(|error| kernel::failure(&error))?;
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
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let stored: Vec<String> = corrected.data.iter().flat_map(stored_as).collect();
    let storers = list_storers(&mut transaction, &stored).await?;
    transaction.commit().await?;
    let data = corrected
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
            kind: if content.kind == kernel_client::ContentKind::Test {
                CorrectedKind::Test
            } else {
                CorrectedKind::Item
            },
            title: content.title,
            version: content.version,
            corrected_at: content.created_at,
            scoring: content.scoring.map(|parts| {
                let named = parts.into_iter().filter_map(CorrectedScoring::from_kernel);
                named.collect()
            }),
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
        })
        .collect();
    Ok(Json(Page {
        data,
        next_cursor: corrected
            .next_cursor
            .map(|cursor| cursor.as_str().to_owned()),
    }))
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
            let itself = (content.kind == kernel_client::ContentKind::Item)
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
    let held = held.await.map_err(failed)?.items;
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
