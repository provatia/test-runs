//! What was corrected since a delivery was created: the later versions of the
//! items it delivers and of its test, and what of one keeps a rescoring from
//! taking it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use provatia_api::{Page, PageQuery};
use provatia_qti::{
    AssessmentItem, Identifier, OutcomeDeclaration, ScoringPart, TestDifference, TestDifferenceKind,
};
use provatia_qti_runtime::{ItemContent, ItemVersionError};
use provatia_service::log;
use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::api::problem::{ApiCredentialProblems, ApiError, Invalid};
use crate::attempts::interaction_states;
use crate::attempts::reevaluation::{self, Refused};
use crate::content::cache::ContentCache;
use crate::content::cached_test::{CachedItem, CachedTest};
use crate::content::test_content;
use crate::database::Transaction;
use crate::deliveries::{self, Delivery, ItemVersion};
use crate::id::{ContentId, ContentKind, DeliveryId, ItemId, RootId, TenantId, TestId};
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;

/// Selects the version that scores each item of the test version `$3` of the
/// test `$2` in the delivery `$1`: the last a rescoring put in place, or else
/// the one it pins.
macro_rules! scoring_versions {
    () => {
        "SELECT pin.item_id AS content_id, coalesce(replacement.version, pin.item_version) AS version
         FROM (SELECT DISTINCT item_id, item_version FROM test_version_items
               WHERE test_id = $2 AND test_version = $3) pin
         LEFT JOIN LATERAL (
             SELECT version FROM delivery_replacements
             WHERE delivery_id = $1 AND content_id = pin.item_id
             ORDER BY rescoring DESC LIMIT 1) replacement ON true"
    };
}

/// Something corrected since a delivery was created: an item it delivers, or
/// its test, whose latest version a rescoring could score its attempts by.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct CorrectedContent {
    /// The item, or the delivery's test.
    id: ContentId,
    kind: CorrectedKind,
    /// The title of the version.
    title: String,
    /// The number of its latest version.
    #[schema(minimum = 1)]
    version: i32,
    /// The root that holds the version.
    root: RootId,
    /// When the version was stored.
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    /// What of the test's scoring changed, of the parts that have a name:
    /// empty where only other rules or labels did. Absent for an item.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    scoring: Option<Vec<CorrectedScoring>>,
    /// The later versions of its items that the version of the test pins,
    /// which a rescoring with it puts in place too. Absent for an item.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    items: Option<Vec<ItemVersion>>,
    /// What a rescoring with the version would be refused for: empty where
    /// the kernel would accept it.
    differences: Vec<Difference>,
}

provatia_api::named_values! {
    /// What of a delivery a corrected version is of.
    #[derive(Debug, Clone, Copy)]
    enum CorrectedKind(
        "a kind of corrected content",
        "What of a delivery a corrected version is of."
    ) {
        Item = "item",
        Test = "test",
    }
}

provatia_api::named_values! {
    /// A part of a test's scoring that has a name.
    #[derive(Debug, Clone, Copy)]
    enum CorrectedScoring(
        "a part of a test's scoring",
        "A part of a test's scoring that has a name."
    ) {
        /// The lookup table of an outcome.
        ConversionTable = "conversion_table",
        /// The mastery value of an outcome, or a rule of outcome processing
        /// that sets an outcome of base type `boolean`.
        PassMark = "pass_mark",
        /// The weight of an item reference.
        Weight = "weight",
    }
}

impl From<ScoringPart> for CorrectedScoring {
    fn from(part: ScoringPart) -> Self {
        match part {
            ScoringPart::ConversionTable => Self::ConversionTable,
            ScoringPart::PassMark => Self::PassMark,
            ScoringPart::Weight => Self::Weight,
        }
    }
}

/// Something of a later version that keeps a rescoring from taking it.
#[derive(Debug, PartialEq, Eq, Serialize, ToSchema)]
#[schema(as = ContentDifference)]
pub(super) struct Difference {
    kind: ContentDifferenceKind,
    /// Where in the test: the title of the test part, section, or item, or
    /// its identifier where it has none; or the interpretation of the
    /// outcome, or its identifier. Absent for the whole test, and for what
    /// else of an item differs.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    place: Option<String>,
    /// What the version does, as the refusal of the rescoring states it.
    #[serde(skip)]
    pub(super) detail: String,
}

provatia_api::named_values! {
    /// What a later version differs in, of a test up to `outcome_kind`, and of
    /// an item from `outcome_missing` on.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum ContentDifferenceKind(
        "a difference of a version",
        "What a later version differs in: of a test each value up to `outcome_kind`, and of an item each from `outcome_missing` on."
    ) {
        /// The items a test part or section names, or the values it gives their
        /// templates.
        Questions = "questions",
        /// The parts and sections, their order, or how a candidate goes through
        /// them.
        Arrangement = "arrangement",
        TimeLimit = "time_limit",
        /// A title, a rubric block, a test feedback, or how one is presented.
        Text = "text",
        /// The version does not declare the outcome.
        OutcomeMissing = "outcome_missing",
        /// The version declares the outcome with another type, or lets other
        /// scores be given for it.
        OutcomeKind = "outcome_kind",
        /// The version declares a response variable otherwise, or asks for it
        /// by no portable custom interaction where the item delivered does.
        Responses = "responses",
        /// The version declares an externally scored outcome otherwise.
        Marks = "marks",
        /// The version presents a stimulus the delivery does not.
        Passage = "passage",
        /// The version of an item has another highest score than the one that
        /// the test counts or that scores the item, or cannot be annulled as
        /// the item is.
        Points = "points",
        /// The kernel does not deliver the version, or not in this test.
        Content = "content",
    }
}

impl Difference {
    /// A difference of an item, of the kind `kind`, that `detail` states.
    fn of_item(kind: ContentDifferenceKind, detail: String) -> Self {
        Self {
            kind,
            place: None,
            detail,
        }
    }

    /// What keeps the test from running with `version`, a version of an item,
    /// as `error` states it.
    fn of_version(error: &ItemVersionError, version: &ItemContent) -> Self {
        let (kind, place) = match error {
            ItemVersionError::Outcome { outcome, .. } => {
                let mut outcomes = version.item().outcome_declarations.iter();
                let kind = if outcomes.any(|declared| declared.identifier == *outcome) {
                    ContentDifferenceKind::OutcomeKind
                } else {
                    ContentDifferenceKind::OutcomeMissing
                };
                (kind, Some(outcome.to_string()))
            }
            ItemVersionError::UnknownReference(_)
            | ItemVersionError::TemplateDefault { .. }
            | ItemVersionError::Test(_) => (ContentDifferenceKind::Content, None),
        };
        Self {
            kind,
            place,
            detail: log::chain(error),
        }
    }

    /// Another highest score of an item, that `detail` states.
    fn of_points(detail: &str) -> Self {
        Self::of_item(ContentDifferenceKind::Points, detail.to_owned())
    }
}

impl From<TestDifference> for Difference {
    fn from(TestDifference { kind, place }: TestDifference) -> Self {
        let of = |place: &Option<String>| {
            let named = place.as_ref().map(|place| format!(" of {place}"));
            named.unwrap_or_default()
        };
        let outcome = || place.as_deref().unwrap_or_default();
        let (kind, detail) = match kind {
            TestDifferenceKind::Questions => (
                ContentDifferenceKind::Questions,
                format!("changes the questions{}", of(&place)),
            ),
            TestDifferenceKind::Arrangement => (
                ContentDifferenceKind::Arrangement,
                format!("changes the arrangement{}", of(&place)),
            ),
            TestDifferenceKind::TimeLimit => (
                ContentDifferenceKind::TimeLimit,
                format!("changes the time limit{}", of(&place)),
            ),
            TestDifferenceKind::Text => (
                ContentDifferenceKind::Text,
                format!("changes the text{}", of(&place)),
            ),
            TestDifferenceKind::OutcomeMissing => (
                ContentDifferenceKind::OutcomeMissing,
                format!("does not declare the outcome {}", outcome()),
            ),
            TestDifferenceKind::OutcomeKind => (
                ContentDifferenceKind::OutcomeKind,
                format!(
                    "declares the outcome {} with another type, or lets other scores be given for it",
                    outcome()
                ),
            ),
        };
        Self {
            kind,
            place,
            detail,
        }
    }
}

#[utoipa::path(
    get,
    path = "/deliveries/{delivery}/corrected-content",
    operation_id = "list_corrected_content",
    tag = "deliveries",
    summary = "List what was corrected since a delivery",
    description = "Each item of the delivery whose latest version is later than the one that scores it there and has \
                   another document, and the delivery's test where the scoring of its latest version, or the highest \
                   score of an item it pins, differs from the one in force; the latest stored first, a page at a \
                   time. Each has what a rescoring with that version would be refused for. A fragment or a response \
                   processing template that an item includes is no part of its document.",
    params(("delivery" = DeliveryId, Path, description = "The delivery"), PageQuery),
    responses(
        (status = 200, description = "A page of the corrected content", body = Page<CorrectedContent>),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["deliveries:read"])),
)]
pub(crate) async fn list(
    credential: Credential,
    State(cache): State<Arc<ContentCache>>,
    delivery: Result<Path<String>, PathRejection>,
    page: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Page<CorrectedContent>>, ApiError> {
    credential.require(Scope::DeliveriesRead)?;
    let id: DeliveryId = provatia_api::from_path(&delivery?.0)?;
    let page = page?.0.validate()?;
    let (mut transaction, _) =
        deliveries::ends::begin_request(&credential.database, credential.tenant, id).await?;
    let delivery = deliveries::load(&mut transaction, id)
        .await?
        .ok_or_else(|| deliveries::not_found(id))?;
    let after = page.after().map(Place::of_cursor).transpose()?;
    let named = (credential.tenant, id);
    let current = load_current(&mut transaction, &cache, named, &delivery).await?;
    let scored = (id, &delivery);
    let mut corrected = latest_test(&mut transaction, &cache, scored, &current).await?;
    let place = (after, page.rows_to_fetch());
    let latest = load_latest(&mut transaction, scored, corrected.is_some(), place).await?;
    let Page {
        data: latest,
        next_cursor,
    } = page.page(latest, |row| Place::of(row).cursor().as_u128());
    let items = latest
        .iter()
        .filter(|row| row.content != delivery.test.uuid())
        .map(|row| (ItemId::from(row.content), row.version))
        .collect();
    let test = (delivery.test, delivery.test_version);
    let mut differences =
        differences_of(&mut transaction, &cache, (test, &current), &items).await?;
    transaction.commit().await?;
    let data = latest
        .into_iter()
        .map(|row| {
            let of_test = row.content == delivery.test.uuid();
            let corrected = corrected.take_if(|_| of_test);
            let (scoring, items, differences) = match corrected {
                Some(compared) => (
                    Some(compared.changed.into_iter().map(Into::into).collect()),
                    Some(
                        compared
                            .items
                            .into_iter()
                            .map(|(item, version)| ItemVersion::new(item, version))
                            .collect(),
                    ),
                    compared.differences,
                ),
                None => (
                    None,
                    None,
                    differences
                        .remove(&(ItemId::from(row.content), row.version))
                        .unwrap_or_default(),
                ),
            };
            let (kind, content) = if of_test {
                (CorrectedKind::Test, ContentKind::Test)
            } else {
                (CorrectedKind::Item, ContentKind::Item)
            };
            CorrectedContent {
                id: ContentId {
                    kind: content,
                    uuid: row.content,
                },
                kind,
                title: row.title,
                version: row.version,
                root: row.root,
                created_at: row.created_at,
                scoring,
                items,
                differences,
            }
        })
        .collect();
    Ok(Json(Page { data, next_cursor }))
}

/// The latest versions of the items that score the delivery `id` otherwise,
/// and `with_test` of its test, the latest first: the first `most` after the
/// place `after`.
async fn load_latest(
    transaction: &mut Transaction,
    (id, delivery): (DeliveryId, &Delivery),
    with_test: bool,
    (after, most): (Option<Place>, i64),
) -> Result<Vec<Latest>, sqlx::Error> {
    sqlx::query_as(concat!(
        "WITH scoring AS (",
        scoring_versions!(),
        "), corrected AS (
             SELECT DISTINCT ON (latest.content_id) latest.* FROM scoring
             JOIN content_versions scored USING (content_id, version)
             CROSS JOIN LATERAL (
                 SELECT * FROM content_versions WHERE content_id = scored.content_id
                 ORDER BY version DESC LIMIT 1) latest
             WHERE latest.version > scored.version AND latest.document <> scored.document
             UNION ALL
             (SELECT * FROM content_versions WHERE $4 AND content_id = $2 ORDER BY version DESC LIMIT 1)
         )
         SELECT content_id AS content, version, title, root_id AS root, created_at
         FROM corrected CROSS JOIN substring(uuid_send(content_id) FROM 9) AS half
         WHERE $5::timestamptz IS NULL OR (created_at, half) < ($5, $6)
         ORDER BY created_at DESC, half DESC LIMIT $7"
    ))
    .bind(id.uuid())
    .bind(delivery.test.uuid())
    .bind(delivery.test_version)
    .bind(with_test)
    .bind(after.map(|place| place.created_at))
    .bind(after.map(|place| place.half.to_be_bytes()))
    .bind(most)
    .fetch_all(&mut **transaction)
    .await
}

/// What scores the delivery `id` of `tenant`: the test version it delivers,
/// with what its rescorings put in place.
pub(super) async fn load_current(
    transaction: &mut Transaction,
    cache: &ContentCache,
    (tenant, id): (TenantId, DeliveryId),
    delivery: &Delivery,
) -> Result<Arc<CachedTest>, ApiError> {
    let latest = delivery.latest_rescoring;
    let (in_force, _) =
        reevaluation::replacements(transaction, id, (latest, latest), &Refused::new()).await?;
    let test = (delivery.test, delivery.test_version);
    test_content::replaced(transaction, cache, tenant, test, &in_force).await
}

/// A version of a delivery's test, beside what scores the delivery.
pub(super) struct ComparedTest {
    /// Whether its scoring differs, or the highest score of an item it pins.
    scores_otherwise: bool,
    /// What of its scoring changed, of the parts that have a name.
    changed: BTreeSet<ScoringPart>,
    /// The versions of items it pins, each later than the one that scores the
    /// item and with another document, which a rescoring with it puts in
    /// place too.
    pub(super) items: BTreeMap<ItemId, i32>,
    /// What a rescoring with it is refused for.
    pub(super) differences: Vec<Difference>,
}

/// An item a test version pins with another document than the one that scores
/// the item in a delivery.
#[derive(sqlx::FromRow)]
struct PinnedOtherwise {
    #[sqlx(try_from = "Uuid")]
    item: ItemId,
    pinned: i32,
    scored: i32,
    title: String,
}

/// How version `version` of the test of the delivery `id` differs from what
/// scores the delivery, `current`; `None` when the test has no such version.
/// Its outcomes were declared for the scores that the items it pins give, so
/// it scores the delivery with those: an item it pins a later version of is
/// replaced with it, and one that was replaced since with a version of
/// another highest score keeps it from scoring the delivery.
pub(super) async fn compare_test(
    transaction: &mut Transaction,
    cache: &ContentCache,
    (id, delivery): (DeliveryId, &Delivery),
    current: &CachedTest,
    version: i32,
) -> Result<Option<ComparedTest>, ApiError> {
    let (test, delivered) = (delivery.test, delivery.test_version);
    let scored = delivery.scored_test_version.unwrap_or(delivered);
    let versions = (delivered, scored, version);
    let Some(scoring) = test_content::compare_scoring(transaction, cache, test, versions).await?
    else {
        return Ok(None);
    };
    let otherwise: Vec<PinnedOtherwise> = sqlx::query_as(concat!(
        "WITH scoring AS (",
        scoring_versions!(),
        ")
         SELECT DISTINCT pinned.content_id AS item, pinned.version AS pinned, scored.version AS scored,
                pinned.title
         FROM test_version_items pin
         JOIN content_versions pinned ON (pinned.content_id, pinned.version) = (pin.item_id, pin.item_version)
         JOIN scoring ON scoring.content_id = pin.item_id
         JOIN content_versions scored ON (scored.content_id, scored.version) = (scoring.content_id, scoring.version)
         WHERE pin.test_id = $2 AND pin.test_version = $4 AND pinned.document <> scored.document
         ORDER BY item, pinned"
    ))
    .bind(id.uuid())
    .bind(test.uuid())
    .bind(delivered)
    .bind(version)
    .fetch_all(&mut **transaction)
    .await?;
    let versions = otherwise.iter().map(|row| (row.item, row.pinned)).collect();
    let mut items =
        compare_items(transaction, cache, ((test, delivered), current), &versions).await?;
    let mut compared = ComparedTest {
        scores_otherwise: scoring.scoring_differs,
        changed: scoring.changed,
        items: BTreeMap::new(),
        differences: scoring.differences.into_iter().map(Into::into).collect(),
    };
    for row in otherwise {
        let Some(item) = items.remove(&(row.item, row.pinned)) else {
            continue;
        };
        let item = match item {
            Err(problem) if problem.may_pass() => return Err(problem),
            item => item.unwrap_or_else(|_| ComparedItem::not_delivered()),
        };
        compared.scores_otherwise |= item.counts_otherwise;
        let refused: Vec<Difference> = if row.pinned > row.scored {
            compared.items.insert(row.item, row.pinned);
            item.differences.into_iter().chain(item.annulment).collect()
        } else {
            let kept = "has another highest score than the one that scores it";
            let differs = item.counts_otherwise.then(|| Difference::of_points(kept));
            differs.into_iter().collect()
        };
        let title = &row.title;
        compared
            .differences
            .extend(refused.into_iter().map(|of_item| Difference {
                place: Some(title.clone()),
                detail: format!("pins a version of the item {title} that {}", of_item.detail),
                ..of_item
            }));
    }
    Ok(Some(compared))
}

/// A version of an item, beside the one that scores it in a delivery.
pub(super) struct ComparedItem {
    /// Whether it declares another highest score.
    counts_otherwise: bool,
    /// What keeps it from replacing that one.
    differences: Vec<Difference>,
    /// What keeps it from giving the points of an annulled item in the place
    /// of that one, where the item is annulled.
    annulment: Option<Difference>,
}

impl ComparedItem {
    /// A version the kernel does not deliver.
    fn not_delivered() -> Self {
        let detail = "the kernel does not deliver".to_owned();
        Self {
            counts_otherwise: false,
            differences: vec![Difference::of_item(ContentDifferenceKind::Content, detail)],
            annulment: None,
        }
    }

    /// What keeps the version from replacing the one in `current` alone,
    /// without a version of the test that pins it: what keeps it from
    /// replacing it at all, and another highest score, where the test
    /// declares one for an outcome of its own, which may sum it. The kernel
    /// writes no other in its place, since nothing tells a sum from a scale
    /// of the author's that happens to equal it.
    pub(super) fn refused_alone(self, current: &CachedTest) -> Vec<Difference> {
        let mut outcomes = current.test().outcome_declarations.iter();
        let is_counted =
            self.counts_otherwise && outcomes.any(|declared| declared.normal_maximum.is_some());
        let detail = "has another highest score than the one the test counts: \
                      rescore with a version of the test that pins it";
        let mut differences = self.differences;
        differences.extend(is_counted.then(|| Difference::of_points(detail)));
        differences
    }
}

/// Each of `versions`, versions of items, beside the ones that `current`, what
/// scores a delivery of the test version `test`, has of them: a response
/// variable or an externally scored outcome declared otherwise, a response it
/// binds no portable custom interaction to where the version delivered binds
/// one, a template default of the test it has no template variable for, and a
/// stimulus the test version does not pin keep it from replacing them.
/// A version the kernel does not deliver has its refusal, and one the tenant
/// does not have is left out.
pub(super) async fn compare_items(
    transaction: &mut Transaction,
    cache: &ContentCache,
    (test, current): ((TestId, i32), &CachedTest),
    versions: &BTreeSet<(ItemId, i32)>,
) -> Result<BTreeMap<(ItemId, i32), Result<ComparedItem, ApiError>>, ApiError> {
    if versions.is_empty() {
        return Ok(BTreeMap::new());
    }
    let versions = test_content::item_versions(transaction, cache, test.0, versions).await?;
    let deliverable: Vec<&CachedItem> = versions
        .values()
        .filter_map(|version| version.as_ref().ok())
        .collect();
    let unpinned = test_content::unpinned_stimuli(transaction, test, &deliverable).await?;
    let mut unpinned = unpinned.into_iter();
    versions
        .into_iter()
        .map(|((item, number), version)| {
            let version = match version {
                Ok(version) => version,
                Err(problem) => return Ok(((item, number), Err(problem))),
            };
            let mut compared = compare(current, item, &version)?;
            compared.differences.extend(unpinned.next().flatten().map(|href| {
                Difference::of_item(
                    ContentDifferenceKind::Passage,
                    format!(
                        "presents the stimulus {href}, which the test version the delivery delivers does not pin"
                    ),
                )
            }));
            Ok(((item, number), Ok(compared)))
        })
        .collect()
}

/// How the latest version of the test of the delivery `id` differs from what
/// scores it, `current`; `None` when a rescoring with it would score no
/// attempt otherwise than the items' own versions do.
async fn latest_test(
    transaction: &mut Transaction,
    cache: &ContentCache,
    (id, delivery): (DeliveryId, &Delivery),
    current: &CachedTest,
) -> Result<Option<ComparedTest>, ApiError> {
    let latest: Option<i32> =
        sqlx::query_scalar("SELECT max(version) FROM content_versions WHERE content_id = $1")
            .bind(delivery.test.uuid())
            .fetch_one(&mut **transaction)
            .await?;
    let scored = delivery
        .scored_test_version
        .unwrap_or(delivery.test_version);
    let Some(latest) = latest.filter(|latest| *latest > scored) else {
        return Ok(None);
    };
    let compared = compare_test(transaction, cache, (id, delivery), current, latest).await?;
    Ok(compared.filter(|compared| compared.scores_otherwise))
}

/// What of each of `items`, latest versions of items of the delivery `id`,
/// keeps it from replacing the version in `current` alone.
async fn differences_of(
    transaction: &mut Transaction,
    cache: &ContentCache,
    (test, current): ((TestId, i32), &CachedTest),
    items: &BTreeSet<(ItemId, i32)>,
) -> Result<BTreeMap<(ItemId, i32), Vec<Difference>>, ApiError> {
    compare_items(transaction, cache, (test, current), items)
        .await?
        .into_iter()
        .map(|(version, compared)| match compared {
            Err(problem) if problem.may_pass() => Err(problem),
            compared => {
                let compared = compared.unwrap_or_else(|_| ComparedItem::not_delivered());
                Ok((version, compared.refused_alone(current)))
            }
        })
        .collect()
}

/// `version` beside each version of `item` that `delivered` pins.
fn compare(
    delivered: &CachedTest,
    item: ItemId,
    version: &CachedItem,
) -> Result<ComparedItem, ApiError> {
    let mut counts_otherwise = false;
    let mut differences = Vec::new();
    let mut annulment = None;
    let pinned = delivered
        .pins()
        .values()
        .filter(|pinned| pinned.item == item);
    for reference in pinned.map(|pinned| &pinned.reference) {
        let replaced = delivered.item(reference).ok_or_else(|| {
            ApiError::unusable_stored("content", "a pinned item reference is missing")
        })?;
        let (ours, theirs) = (replaced.item(), version.content.item());
        counts_otherwise |= has_other_maximum(ours, theirs);
        if replaced.is_annulled() {
            let refused = version.content.annulled(&version.content).err();
            annulment = refused.map(|error| {
                Difference::of_points(&format!("cannot be annulled, as the item is: {error}"))
            });
        }
        let found = [
            replaced.differing_response(&version.content).map(|response| {
                Difference::of_item(
                    ContentDifferenceKind::Responses,
                    format!("declares the response variable {response} otherwise than the version the delivery delivers"),
                )
            }),
            differing_external_outcome(ours, theirs).map(|outcome| {
                Difference::of_item(
                    ContentDifferenceKind::Marks,
                    format!("declares the externally scored outcome {outcome} otherwise than the version the delivery delivers"),
                )
            }),
            unbound_response(ours, theirs).map(|response| {
                Difference::of_item(
                    ContentDifferenceKind::Responses,
                    format!("binds no portable custom interaction to the response {response}, which the version the delivery delivers binds one to"),
                )
            }),
            delivered
                .with_item_version(reference, Arc::clone(&version.content))
                .err()
                .map(|error| Difference::of_version(&error, &version.content)),
        ];
        for difference in found.into_iter().flatten() {
            if !differences.contains(&difference) {
                differences.push(difference);
            }
        }
    }
    Ok(ComparedItem {
        counts_otherwise,
        differences,
        annulment,
    })
}

/// Whether `version` declares another highest value for an outcome of
/// `delivered`.
fn has_other_maximum(delivered: &AssessmentItem, version: &AssessmentItem) -> bool {
    let maximum = |declared: &OutcomeDeclaration| {
        let maximum = declared.normal_maximum.as_ref()?;
        Some(*maximum.value())
    };
    delivered.outcome_declarations.iter().any(|ours| {
        let mut theirs = version.outcome_declarations.iter();
        theirs
            .any(|theirs| theirs.identifier == ours.identifier && maximum(theirs) != maximum(ours))
    })
}

/// The first response, in order of identifier, that a portable custom
/// interaction of `delivered` is bound to and none of `version` is, whose
/// stored interaction states `version` could then not take.
fn unbound_response<'i>(
    delivered: &'i AssessmentItem,
    version: &AssessmentItem,
) -> Option<&'i Identifier> {
    let bound = interaction_states::bound_responses(version);
    interaction_states::bound_responses(delivered)
        .into_iter()
        .find(|response| !bound.contains(response))
}

/// The first outcome, in order of identifier, that one of `delivered` and
/// `version` declares externally scored and the other declares otherwise:
/// not externally scored, or with another cardinality, base type, or
/// `external-scored` value.
fn differing_external_outcome<'i>(
    delivered: &'i AssessmentItem,
    version: &'i AssessmentItem,
) -> Option<&'i Identifier> {
    let declared = |item: &'i AssessmentItem| {
        item.outcome_declarations
            .iter()
            .filter_map(|declaration| {
                let scored = declaration.external_scored?;
                Some((
                    &declaration.identifier,
                    (declaration.cardinality, declaration.base_type, scored),
                ))
            })
            .collect::<BTreeMap<_, _>>()
    };
    let (ours, theirs) = (declared(delivered), declared(version));
    ours.keys()
        .chain(theirs.keys())
        .filter(|identifier| ours.get(*identifier) != theirs.get(*identifier))
        .min()
        .copied()
}

/// The latest version of a content object.
#[derive(sqlx::FromRow)]
struct Latest {
    content: Uuid,
    version: i32,
    title: String,
    #[sqlx(try_from = "Uuid")]
    root: RootId,
    created_at: OffsetDateTime,
}

/// Where the latest version of a content object stands in the list: by when
/// it was stored, and among those stored at once by the second half of the
/// content object's identifier, which is random. The cursor of a page is the
/// place itself, since the content object at its end may have a later version
/// by the next page, and with it another place.
#[derive(Clone, Copy)]
struct Place {
    created_at: OffsetDateTime,
    half: u64,
}

impl Place {
    fn of(latest: &Latest) -> Self {
        Self {
            created_at: latest.created_at,
            half: latest.content.as_u64_pair().1,
        }
    }

    /// The place as a cursor holds it: the microseconds of its time, which
    /// are all that the database keeps, and the half.
    fn cursor(self) -> Uuid {
        let microseconds = self.created_at.unix_timestamp_nanos() / 1000;
        Uuid::from_u64_pair(u64::try_from(microseconds).unwrap_or_default(), self.half)
    }

    /// The place that `cursor` holds.
    fn of_cursor(cursor: Uuid) -> Result<Self, ApiError> {
        let (microseconds, half) = cursor.as_u64_pair();
        match OffsetDateTime::from_unix_timestamp_nanos(i128::from(microseconds) * 1000) {
            Ok(created_at) => Ok(Self { created_at, half }),
            Err(_) => Err(ApiError::invalid_request(vec![Invalid::field(
                "cursor",
                "is not a cursor this list returned",
            )])),
        }
    }
}
