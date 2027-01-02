//! What was corrected since a delivery was created: the later versions of the
//! items it delivers and of its test, and what of one keeps a rescoring from
//! taking it.

use std::collections::{BTreeMap, BTreeSet};
use std::mem;
use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use provatia_api::{Page, PageQuery};
use provatia_qti::{
    AssessmentItem, Identifier, ItemChange, OutcomeDeclaration, ScoringPart, TestDifference,
    TestDifferenceKind,
};
use provatia_qti_runtime::{ItemContent, ItemVersionError};
use provatia_service::log;
use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::api::blocking;
use crate::api::problem::{ApiCredentialProblems, ApiError, Invalid};
use crate::attempts::interaction_states;
use crate::attempts::management::rescoring::is_annulled;
use crate::attempts::management::scored_before::{self, Returned};
use crate::attempts::reevaluation::{self, Refused};
use crate::content::cache::ContentCache;
use crate::content::cached_test::{CachedItem, CachedTest};
use crate::content::changed_documents::{self, ChangedDocuments};
use crate::content::pins::{self, PinnedItem};
use crate::content::presented::{Presented, corrects};
use crate::content::test_content::Deliverable;
use crate::content::{test_content, versions};
use crate::database::Transaction;
use crate::deliveries::{self, Delivery, DeliveryState};
use crate::id::{ContentId, ContentKind, DeliveryId, ItemId, RootId, StimulusId, TenantId};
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
/// its test, whose latest version a rescoring could score its attempts by; or,
/// while it is open, a stimulus or a section that it presents.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct CorrectedContent {
    /// The item, the delivery's test, the stimulus, or the section.
    id: ContentId,
    kind: CorrectedKind,
    /// The title of the version.
    title: String,
    /// The number of its latest version, and of a stimulus that of the latest
    /// which the delivery's items find.
    #[schema(minimum = 1)]
    version: i32,
    /// The root that holds the version.
    root: RootId,
    /// When the version was stored.
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    /// What of the item the version changes, beside the one that scores it
    /// here: empty where only its title, a label, or the name of a file is
    /// another. Absent but for an item that the kernel delivers.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    changes: Option<Vec<ChangedPart>>,
    /// The number of the latest version before the one that scores the item or
    /// the test here, or that presents the stimulus, of which the version has
    /// the document and the files again.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 1)]
    restored_version: Option<i32>,
    /// The last rescoring that put another version in the place of one with the
    /// same document and files, by its place among those that the delivery
    /// accepted, counted from 1. Absent where none of these scored the delivery
    /// before, and of a stimulus and a section.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 1)]
    replaced_by: Option<i32>,
    /// Whether the item is annulled here, which a rescoring with the version
    /// alone ends. Absent but for an item.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    annulled: Option<bool>,
    /// What of the test's scoring changed, of the parts that have a name:
    /// empty where only other rules or labels did. Absent where none did, and
    /// but for the test.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    scoring: Option<Vec<CorrectedScoring>>,
    /// The later versions of its items that the version of the test pins,
    /// which a rescoring with it puts in place too. Absent but for the test.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    items: Option<Vec<CorrectedItem>>,
    /// The stimuli that the version of the test pins, in a later version than
    /// the delivery presents or of a later version of an item, which whoever
    /// starts after a rescoring with it is presented. Absent but for the test.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    stimuli: Option<Vec<CorrectedStimulus>>,
    /// Whether the version of the test shows another picture, sound, or
    /// stylesheet in its own instructions and feedback, or in those of its
    /// sections, which whoever starts after a rescoring with it is presented.
    /// Absent but for the test.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    other_files: Option<bool>,
    /// What a rescoring with the version would be refused for: empty where
    /// the kernel would accept it.
    differences: Vec<Difference>,
}

/// An item that a corrected version of a test pins in a later version. Each
/// member is as that of an item of the list.
#[derive(Debug, Serialize, ToSchema)]
pub(super) struct CorrectedItem {
    /// The item.
    item: ItemId,
    /// The number of the version.
    #[schema(minimum = 1)]
    version: i32,
    /// The title of the version.
    title: String,
    /// What of the item the version changes. Absent where the kernel does not
    /// deliver it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    changes: Option<Vec<ChangedPart>>,
    /// The number of the earlier version that it is again, if it is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 1)]
    restored_version: Option<i32>,
    /// The last rescoring of this delivery that put another in its place, if
    /// one did.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 1)]
    replaced_by: Option<i32>,
}

/// A stimulus that a corrected version of a test brings.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct CorrectedStimulus {
    /// The stimulus.
    stimulus: StimulusId,
    /// The number of the version.
    #[schema(minimum = 1)]
    version: i32,
    /// The title of the version.
    title: String,
    /// The number of the earlier version that it is again, if it is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false, minimum = 1)]
    restored_version: Option<i32>,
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
        /// It goes with a version of the test that pins it.
        Stimulus = "stimulus",
        /// Its latest version refers to other items, which no rescoring brings.
        Section = "section",
    }
}

provatia_api::named_values! {
    /// A part of an item that a later version may change.
    #[derive(Debug, Clone, Copy)]
    enum ChangedPart(
        "a part of an item",
        "A part of an item that a later version may change."
    ) {
        /// The correct responses.
        Key = "key",
        /// All else that decides the score, such as what a wrong answer costs.
        Scoring = "scoring",
        /// What a candidate reads and chooses from, and the stimuli beside it.
        Text = "text",
        /// The files that this names, those that they load, and its modules.
        Files = "files",
        /// The feedback, with its files.
        Explanation = "explanation",
        /// The rubric blocks that no candidate sees, with their files.
        Guide = "guide",
    }
}

impl From<ItemChange> for ChangedPart {
    fn from(change: ItemChange) -> Self {
        match change {
            ItemChange::Key => Self::Key,
            ItemChange::Scoring => Self::Scoring,
            ItemChange::Text => Self::Text,
            ItemChange::Files => Self::Files,
            ItemChange::Explanation => Self::Explanation,
            ItemChange::Guide => Self::Guide,
        }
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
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
    /// What a later version differs in, of a test up to `outcome_kind`, of an
    /// item from `outcome_missing` on, and of a section `questions`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum ContentDifferenceKind(
        "a difference of a version",
        "What a later version differs in: of a test each value up to `outcome_kind`, of an item, one that the test pins included, each from `outcome_missing` on, and of a section `questions`."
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
        /// The scoring of the version names an option, or a pair, that a
        /// version which scored the delivery as a candidate started did not let
        /// them choose.
        ChoiceMissing = "choice_missing",
        /// The version declares an externally scored outcome otherwise.
        Marks = "marks",
        /// The version presents a stimulus the delivery does not, or is one: it
        /// goes with a version of the test that pins it.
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
    /// A difference of the kind `kind` that `detail` states, of no place of a
    /// test.
    fn of(kind: ContentDifferenceKind, detail: String) -> Self {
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
        Self::of(ContentDifferenceKind::Points, detail.to_owned())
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
    description = "Each item of the delivery whose latest version corrects the one that scores it there, and the \
                   delivery's test where the scoring of its latest version, or the highest score of an item it pins, \
                   differs from the one in force, or where a corrected item that it pins refers to another stimulus; \
                   the latest stored first, a page at a time. Each has what a rescoring with that version would be \
                   refused for.\n\n\
                   A later version corrects an earlier one where its document is another; where a picture, a sound, or \
                   a stylesheet that the document names, a file that such a stylesheet loads, or one that a module of \
                   it may load has other bytes; and where a reference of an item leads to another stimulus. The files \
                   count as their root held them when the version was stored; what a module may load counts as other \
                   in any other root where a request of its own stored one of the versions. A fragment or a response \
                   processing template that an item includes does not count.\n\n\
                   What an item asks is the same in both versions where `changes` has neither `text` nor `files`. A \
                   template that is another counts as `scoring` and `text`. Of the versions that a stimulus has, \
                   `changes` tells nothing.\n\n\
                   Of a delivery that is open, also what whoever starts next is presented as it was: the test where \
                   its latest version pins a corrected stimulus, or shows another file itself; a stimulus of which its \
                   items find a corrected version that no version of the test pins yet; and a section whose latest \
                   version refers to other items.",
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
    let mut corrections = load_corrections(&mut transaction, &cache, scored, &current).await?;
    let place = (after, page.rows_to_fetch());
    let latest = load_latest(&mut transaction, scored, &corrections, place).await?;
    let Page {
        data: latest,
        next_cursor,
    } = page.page(latest, |row| Place::of(row).cursor().as_u128());
    let items = latest
        .iter()
        .filter(|row| row.kind == ContentKind::Item)
        .map(|row| (ItemId::from(row.content), row.version))
        .collect();
    let mut compared = compare_alone(&mut transaction, &cache, scored, &current, &items).await?;
    let with_test = corrections.test.iter().flat_map(|test| test.items.values());
    let later = latest.iter().map(|row| (row.content, row.version));
    let later = later.chain(with_test.map(|it| (it.item.uuid(), it.pinned)));
    let with_test = corrections.stimuli.iter();
    let later = later.chain(with_test.map(|it| (it.stimulus.uuid(), it.version)));
    let later: Vec<_> = later.collect();
    let returned = Returned::load(&mut transaction, scored, &current, &later).await?;
    transaction.commit().await?;
    let data = latest
        .into_iter()
        .map(|row| {
            let item = (ItemId::from(row.content), row.version);
            match row.kind {
                ContentKind::Item => {
                    let (changes, differences) = compared.remove(&item).unwrap_or_default();
                    let version = (row.content, row.version);
                    CorrectedContent {
                        changes,
                        restored_version: returned.restored(version),
                        replaced_by: returned.replaced_by(version),
                        annulled: Some(is_annulled(&current, item.0)),
                        ..CorrectedContent::new(row, CorrectedKind::Item, differences)
                    }
                }
                ContentKind::Test => corrections.of_test(row, &returned),
                ContentKind::Stimulus => {
                    let restored_version = returned.restored((row.content, row.version));
                    let differences = corrections.waits_for();
                    CorrectedContent {
                        restored_version,
                        ..CorrectedContent::new(row, CorrectedKind::Stimulus, differences)
                    }
                }
                ContentKind::Section => {
                    let detail = "refers to other items".to_owned();
                    let changed = Difference::of(ContentDifferenceKind::Questions, detail);
                    CorrectedContent::new(row, CorrectedKind::Section, vec![changed])
                }
            }
        })
        .collect();
    Ok(Json(Page { data, next_cursor }))
}

impl CorrectedContent {
    /// The version `latest`, which a rescoring would be refused with for
    /// `differences`.
    fn new(latest: Latest, kind: CorrectedKind, differences: Vec<Difference>) -> Self {
        Self {
            id: ContentId {
                kind: latest.kind,
                uuid: latest.content,
            },
            kind,
            title: latest.title,
            version: latest.version,
            root: latest.root,
            created_at: latest.created_at,
            changes: None,
            restored_version: None,
            replaced_by: None,
            annulled: None,
            scoring: None,
            items: None,
            stimuli: None,
            other_files: None,
            differences,
        }
    }
}

/// What was corrected of a delivery beside its items.
struct Corrections {
    /// The latest version of its test, where that is later than the one that
    /// scores the delivery.
    test: Option<ComparedTest>,
    documents: ChangedDocuments,
    /// The stimuli that this version brings.
    stimuli: Vec<CorrectedStimulus>,
}

impl Corrections {
    /// Whether a rescoring with the test would score an attempt otherwise than
    /// the items' own versions do, or present another stimulus or file.
    fn hold_test(&self) -> bool {
        let scores_otherwise = self.test.as_ref().is_some_and(|test| test.scores_otherwise);
        scores_otherwise || !self.stimuli.is_empty() || self.documents.files
    }

    /// The test, as `latest`, its latest version, with what `returned` tells of
    /// it, of its items, and of its stimuli.
    fn of_test(&mut self, latest: Latest, returned: &Returned) -> CorrectedContent {
        let Some(compared) = self.test.take() else {
            return CorrectedContent::new(latest, CorrectedKind::Test, Vec::new());
        };
        let version = (latest.content, latest.version);
        let stimuli = mem::take(&mut self.stimuli).into_iter();
        let stimuli = stimuli.map(|it| CorrectedStimulus {
            restored_version: returned.restored((it.stimulus.uuid(), it.version)),
            ..it
        });
        let changed = compared.changed.into_iter().map(Into::into).collect();
        let items = compared.items.into_values().map(|it| {
            let version = (it.item.uuid(), it.pinned);
            CorrectedItem {
                item: it.item,
                version: it.pinned,
                title: it.title,
                changes: it.changes,
                restored_version: returned.restored(version),
                replaced_by: returned.replaced_by(version),
            }
        });
        CorrectedContent {
            restored_version: returned.restored(version),
            replaced_by: returned.replaced_by(version),
            scoring: compared.scores_otherwise.then_some(changed),
            items: Some(items.collect()),
            stimuli: Some(stimuli.collect()),
            other_files: Some(self.documents.files),
            ..CorrectedContent::new(latest, CorrectedKind::Test, compared.differences)
        }
    }

    /// What keeps a stimulus that the test does not pin yet from being
    /// presented: that a version of the test has to pin it, or what the next
    /// one would be refused for, since it is made of the latest.
    fn waits_for(&self) -> Vec<Difference> {
        let of_test = self.test.iter().flat_map(|test| &test.differences);
        let of_test: Vec<Difference> = of_test.cloned().collect();
        if of_test.is_empty() {
            let detail = "goes with a version of the test that pins it".to_owned();
            return vec![Difference::of(ContentDifferenceKind::Passage, detail)];
        }
        of_test
    }
}

/// What was corrected of the delivery `id`, which `current` scores, beside its
/// items. Nobody starts a closed one, so that what it would present matters no
/// more.
async fn load_corrections(
    transaction: &mut Transaction,
    cache: &ContentCache,
    (id, delivery): (DeliveryId, &Delivery),
    current: &Arc<CachedTest>,
) -> Result<Corrections, ApiError> {
    let latest = latest_test(transaction, cache, (id, delivery), current).await?;
    let (version, mut test) = latest.unzip();
    let documents = if delivery.state == DeliveryState::Closed {
        ChangedDocuments::default()
    } else {
        let corrected = delivery.corrected_tests();
        let versions = ((delivery.test_version, &*corrected), version);
        changed_documents::load(transaction, delivery.test, versions, current).await?
    };
    let mut brought = test
        .as_mut()
        .map_or_default(|test| mem::take(&mut test.stimuli));
    brought.extend(&documents.pinned);
    let brought = brought
        .into_iter()
        .map(|(id, version)| (id.uuid(), version));
    let stimuli = versions::list_titles(transaction, &brought.collect::<Vec<_>>())
        .await?
        .into_iter()
        .map(|(id, version, title)| CorrectedStimulus {
            stimulus: StimulusId::from(id),
            version,
            title,
            restored_version: None,
        })
        .collect();
    Ok(Corrections {
        test,
        documents,
        stimuli,
    })
}

/// The latest versions of the items that score the delivery `id` otherwise,
/// and of what `corrections` holds, the latest first: the first `most` after
/// the place `after`.
async fn load_latest(
    transaction: &mut Transaction,
    (id, delivery): (DeliveryId, &Delivery),
    corrections: &Corrections,
    (after, most): (Option<Place>, i64),
) -> Result<Vec<Latest>, sqlx::Error> {
    let ChangedDocuments {
        unpinned, sections, ..
    } = &corrections.documents;
    let documents = || {
        let stimuli = unpinned.iter().map(|(id, version)| (id.uuid(), *version));
        stimuli.chain(sections.iter().map(|(id, version)| (id.uuid(), *version)))
    };
    sqlx::query_as(concat!(
        "WITH scoring AS (",
        scoring_versions!(),
        "), corrected (tenant_id, content_id, version, title, root_id, created_at) AS (
             SELECT DISTINCT ON (latest.content_id) latest.tenant_id, latest.content_id, latest.version,
                    latest.title, latest.root_id, latest.created_at
             FROM scoring
             JOIN content_versions scored USING (content_id, version)
             CROSS JOIN LATERAL (
                 SELECT * FROM content_versions WHERE content_id = scored.content_id
                 ORDER BY version DESC LIMIT 1) latest
             WHERE latest.version > scored.version AND ",
        corrects!("latest", "scored"),
        "    UNION ALL
             (SELECT tenant_id, content_id, version, title, root_id, created_at FROM content_versions
              WHERE $4 AND content_id = $2 ORDER BY version DESC LIMIT 1)
             UNION ALL
             SELECT tenant_id, content_id, version, title, root_id, created_at FROM content_versions
             JOIN unnest($8::uuid[], $9::integer[]) AS document (content_id, version) USING (content_id, version)
         )
         SELECT content_id AS content, o.kind, corrected.version, corrected.title, corrected.root_id AS root,
                corrected.created_at
         FROM corrected JOIN content_objects o USING (tenant_id, content_id)
         CROSS JOIN substring(uuid_send(content_id) FROM 9) AS half
         WHERE $5::timestamptz IS NULL OR (corrected.created_at, half) < ($5, $6)
         ORDER BY corrected.created_at DESC, half DESC LIMIT $7"
    ))
    .bind(id.uuid())
    .bind(delivery.test.uuid())
    .bind(delivery.test_version)
    .bind(corrections.hold_test())
    .bind(after.map(|place| place.created_at))
    .bind(after.map(|place| place.half.to_be_bytes()))
    .bind(most)
    .bind(documents().map(|(id, _)| id).collect::<Vec<_>>())
    .bind(documents().map(|(_, version)| version).collect::<Vec<_>>())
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
    /// The versions of items it pins, each a correction of the one that scores
    /// the item, which a rescoring with it puts in place too.
    pub(super) items: BTreeMap<ItemId, PinnedOtherwise>,
    /// The versions of the stimuli of these items that the delivery does not
    /// present in any version.
    stimuli: BTreeMap<StimulusId, i32>,
    /// What a rescoring with it is refused for.
    pub(super) differences: Vec<Difference>,
}

/// An item a test version pins in a version that corrects the one that scores
/// the item in a delivery, or that this one corrects.
#[derive(sqlx::FromRow)]
pub(super) struct PinnedOtherwise {
    #[sqlx(try_from = "Uuid")]
    item: ItemId,
    pub(super) pinned: i32,
    scored: i32,
    title: String,
    /// What the pinned version changes, unless the kernel does not deliver it.
    #[sqlx(skip)]
    changes: Option<Vec<ChangedPart>>,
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
    current: &Arc<CachedTest>,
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
         WHERE pin.test_id = $2 AND pin.test_version = $4 AND ",
        corrects!("pinned", "scored"),
        " ORDER BY item, pinned"
    ))
    .bind(id.uuid())
    .bind(test.uuid())
    .bind(delivered)
    .bind(version)
    .fetch_all(&mut **transaction)
    .await?;
    let versions = otherwise.iter().map(|row| (row.item, row.pinned)).collect();
    let mut corrected = delivery.corrected_tests();
    let presenting = [&[delivered], &*corrected].concat();
    let presented = pins::list_last_stimuli(transaction, test, &presenting).await?;
    corrected.push(version);
    let in_force = (&*corrected, current);
    let mut items = compare_items(transaction, cache, (id, delivery), in_force, &versions).await?;
    let mut compared = ComparedTest {
        scores_otherwise: scoring.scoring_differs,
        changed: scoring.changed,
        items: BTreeMap::new(),
        stimuli: BTreeMap::new(),
        differences: scoring.differences.into_iter().map(Into::into).collect(),
    };
    for mut row in otherwise {
        let Some(item) = items.remove(&(row.item, row.pinned)) else {
            continue;
        };
        let item = match item {
            Err(problem) if problem.may_pass() => return Err(problem),
            item => item.unwrap_or_else(|_| ComparedItem::not_delivered()),
        };
        compared.scores_otherwise |= item.counts_otherwise;
        let refused: Vec<Difference> = if row.pinned > row.scored {
            let stimuli = item.stimuli.into_iter();
            let brought = stimuli.filter(|(stimulus, _)| !presented.contains_key(stimulus));
            compared.stimuli.extend(brought);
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
        if row.pinned > row.scored {
            row.changes = item.changes;
            compared.items.insert(row.item, row);
        }
    }
    Ok(Some(compared))
}

/// A version of an item, beside the one that scores it in a delivery.
pub(super) struct ComparedItem {
    /// Whether it declares another highest score.
    counts_otherwise: bool,
    /// What it changes, unless the kernel does not deliver it.
    changes: Option<Vec<ChangedPart>>,
    /// The stimuli that it is presented with, unless one of them is not pinned.
    stimuli: Vec<(StimulusId, i32)>,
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
            changes: None,
            stimuli: Vec::new(),
            differences: vec![Difference::of(ContentDifferenceKind::Content, detail)],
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
/// scores the delivery `id`, has of them: a response variable or an externally
/// scored outcome declared otherwise, a response it binds no portable custom
/// interaction to where the version delivered binds one, a template default of
/// the test it has no template variable for, a scoring that names an option
/// which a version that scored the delivery lacks, and a stimulus that neither
/// the test version delivered nor one of `corrected`, those that rescorings put
/// in place, pins keep it from replacing them.
/// A version the kernel does not deliver has its refusal, and one the tenant
/// does not have is left out.
pub(super) async fn compare_items(
    transaction: &mut Transaction,
    cache: &ContentCache,
    (id, delivery): (DeliveryId, &Delivery),
    (corrected, current): (&[i32], &Arc<CachedTest>),
    versions: &BTreeSet<(ItemId, i32)>,
) -> Result<BTreeMap<(ItemId, i32), Result<ComparedItem, ApiError>>, ApiError> {
    if versions.is_empty() {
        return Ok(BTreeMap::new());
    }
    let test = delivery.test;
    let items: Vec<Uuid> = versions.iter().map(|(item, _)| item.uuid()).collect();
    let scored = scored_before::list(transaction, (id, delivery), &items).await?;
    let given = scored.into_iter().filter(|it| it.was_given);
    let given: BTreeSet<_> = given.map(|it| (it.content.into(), it.version)).collect();
    let requested = versions | &given;
    let mut read = test_content::item_versions(transaction, cache, test, &requested).await?;
    let choices_missing = choices_missing(&read, versions, &given);
    read.retain(|version, _| versions.contains(version));
    let deliverable: Vec<&CachedItem> = read
        .values()
        .filter_map(|version| version.as_ref().ok())
        .collect();
    let pinning = (delivery.test_version, corrected);
    let stimuli = test_content::item_stimuli(transaction, test, pinning, &deliverable).await?;
    let pins = current.pins().values();
    let pinned = pins.filter(|pin| items.contains(&pin.item.uuid()));
    let compared = pinned
        .map(|pin| (pin.item, pin.version))
        .chain(versions.iter().copied());
    let compared: Vec<_> = compared
        .map(|(item, version)| (item.uuid(), version))
        .collect();
    let presented = versions::list_presented(transaction, &compared).await?;
    let current = Arc::clone(current);
    blocking::run(move || {
        let mut stimuli = stimuli.into_iter();
        let compare = |((item, number), version): (_, Deliverable)| {
            let version = match version {
                Ok(version) => version,
                Err(problem) => return Ok(((item, number), Err(problem))),
            };
            let mut compared = compare(&current, (item, number), &version, &presented)?;
            compared.differences.extend(choices_missing.get(&(item, number)).cloned());
            match stimuli.next() {
                Some(Ok(stimuli)) => compared.stimuli = stimuli,
                Some(Err(href)) => compared.differences.push(Difference::of(
                    ContentDifferenceKind::Passage,
                    format!(
                        "presents the stimulus {href}, which the test version the delivery delivers does not pin: \
                         rescore with a version of the test that pins it"
                    ),
                )),
                None => {}
            }
            Ok(((item, number), Ok(compared)))
        };
        read.into_iter().map(compare).collect()
    })
    .await
}

/// By each of `versions`, of those of `read`, whose scoring names an option or
/// a pair that one of `given`, those that a candidate was given, did not let
/// them choose, the first such.
fn choices_missing(
    read: &BTreeMap<(ItemId, i32), Deliverable>,
    versions: &BTreeSet<(ItemId, i32)>,
    given: &BTreeSet<(ItemId, i32)>,
) -> BTreeMap<(ItemId, i32), Difference> {
    let document = |version| Some(read.get(&version)?.as_ref().ok()?.content.item());
    let missing = |(item, version): &(ItemId, i32)| {
        let later = document((*item, *version))?;
        let given = given.range((*item, i32::MIN)..=(*item, i32::MAX)).copied();
        let (earlier, option) = given
            .filter_map(|given| Some((given.1, later.options_missing_in(document(given)?))))
            .find_map(|(given, missing)| Some((given, missing.into_iter().next()?)))?;
        let detail = format!(
            "names {option} in its scoring, which nobody who was given version {earlier} could choose"
        );
        let difference = Difference::of(ContentDifferenceKind::ChoiceMissing, detail);
        Some(((*item, *version), difference))
    };
    versions.iter().filter_map(missing).collect()
}

/// The latest version of the test of the delivery `id`, where it is later than
/// the one that scores it, and how it differs from what does, `current`.
async fn latest_test(
    transaction: &mut Transaction,
    cache: &ContentCache,
    (id, delivery): (DeliveryId, &Delivery),
    current: &Arc<CachedTest>,
) -> Result<Option<(i32, ComparedTest)>, ApiError> {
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
    Ok(compared.map(|compared| (latest, compared)))
}

/// What a version of an item changes, unless the kernel does not deliver it,
/// and what keeps it from replacing the one that scores the item alone.
type ComparedAlone = (Option<Vec<ChangedPart>>, Vec<Difference>);

/// Each of `items`, latest versions of items of the delivery `id`, beside the
/// one in `current`.
async fn compare_alone(
    transaction: &mut Transaction,
    cache: &ContentCache,
    (id, delivery): (DeliveryId, &Delivery),
    current: &Arc<CachedTest>,
    items: &BTreeSet<(ItemId, i32)>,
) -> Result<BTreeMap<(ItemId, i32), ComparedAlone>, ApiError> {
    let corrected = delivery.corrected_tests();
    let in_force = (&*corrected, current);
    compare_items(transaction, cache, (id, delivery), in_force, items)
        .await?
        .into_iter()
        .map(|(version, compared)| match compared {
            Err(problem) if problem.may_pass() => Err(problem),
            compared => {
                let mut compared = compared.unwrap_or_else(|_| ComparedItem::not_delivered());
                let changes = compared.changes.take();
                Ok((version, (changes, compared.refused_alone(current))))
            }
        })
        .collect()
}

/// Version `number` of `item`, `version`, beside each version of it that
/// `delivered` pins, each with what it presents in `presented`.
fn compare(
    delivered: &CachedTest,
    (item, number): (ItemId, i32),
    version: &CachedItem,
    presented: &BTreeMap<(Uuid, i32), Presented>,
) -> Result<ComparedItem, ApiError> {
    let mut counts_otherwise = false;
    let mut differences = Vec::new();
    let mut annulment = None;
    let mut changes = BTreeSet::new();
    let presented = |version| {
        let presented = presented.get(&(item.uuid(), version));
        presented.ok_or_else(|| ApiError::unusable_stored("content", "an item version is missing"))
    };
    let presents = presented(number)?;
    let pins = delivered.pins().values();
    let pinned: Vec<&PinnedItem> = pins.filter(|pinned| pinned.item == item).collect();
    for scored in pinned
        .iter()
        .map(|pinned| pinned.version)
        .collect::<BTreeSet<_>>()
    {
        let replaced = delivered.item_version(item, scored)?.content.item();
        changes.extend(presented(scored)?.changes(replaced, (version.content.item(), presents)));
    }
    for reference in pinned.into_iter().map(|pinned| &pinned.reference) {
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
                Difference::of(
                    ContentDifferenceKind::Responses,
                    format!("declares the response variable {response} otherwise than the version the delivery delivers"),
                )
            }),
            differing_external_outcome(ours, theirs).map(|outcome| {
                Difference::of(
                    ContentDifferenceKind::Marks,
                    format!("declares the externally scored outcome {outcome} otherwise than the version the delivery delivers"),
                )
            }),
            unbound_response(ours, theirs).map(|response| {
                Difference::of(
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
        changes: Some(changes.into_iter().map(Into::into).collect()),
        stimuli: Vec::new(),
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
    kind: ContentKind,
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
