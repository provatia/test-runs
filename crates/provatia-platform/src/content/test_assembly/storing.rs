//! Assembling a test: the versions of the items and the question sets an
//! assembly names, the maxima of its items' scores, what of the assembly
//! they refuse, and its document, which is stored.

use std::collections::{BTreeSet, HashMap, HashSet};

use provatia_api::{InvalidField, RequestError, json_pointer};
use provatia_kernel_client::{Client, ContentQuery, PlacedSection, Root};
use provatia_qti::Identifier;

use super::paper_points::PaperPoints;
use super::qti_document::{self, Maxima, PlacedSet, TopicScores, extents};
use super::{AssembledVersion, Assembly, PartSection, ScoreScale, ShownEach, TopicIdentifiers};
use crate::api::authenticated::Authenticated;
use crate::api::idempotency::Once;
use crate::api::kernel;
use crate::api::problem::ApiError;
use crate::content::endpoints::MAX_IDS;
use crate::content::placing::{MAX_ITEMS, ToPlace, item_points};
use crate::content::question_sets::{self, StoredSet};
use crate::content::storing::{Document, earlier, generated, store};
use crate::database::organization_transaction;
use crate::id::{OrganizationId, TestId};
use crate::kernel::descriptions::ItemVersion;
use crate::results::candidate::MAX_OUTCOMES_READ;
use crate::state::ApiState;

/// What an assembly creates.
#[derive(Debug)]
pub(crate) enum Target {
    /// A test, with the QTI identifier stated or one generated for it.
    New(Option<Identifier>),
    /// The next version of the test, which has the QTI identifier, and whose
    /// earlier versions gave their scores by topic these.
    NextVersion(TestId, Identifier, TopicIdentifiers),
}

/// Assembles `target` from `assembly` in the kernel, asked with `client`,
/// once for the request `once` of `authenticated`, and records it, returning
/// the test and the number of the version assembled; a repeat returns those
/// of the first request.
///
/// # Errors
///
/// Refuses an item the item bank lacks, by its place in the assembly, and
/// what the kernel refuses, with its code and diagnostics; answers 404 when
/// the test was deleted.
pub(crate) async fn assemble(
    (state, client): (&ApiState, &Client),
    authenticated: &Authenticated,
    once: &Once,
    target: Target,
    mut assembly: Assembly,
) -> Result<(TestId, u32), ApiError> {
    let organization = authenticated.organization();
    if let Some(assembled) = earlier(state, organization, once).await? {
        return Ok(assembled);
    }
    let earlier_identifiers = identifiers_before(state, organization, &target).await?;
    assembly.identify(earlier_identifiers.clone());
    let key = once.kernel_key(organization, "assemble root");
    let root = to_place(&assembly).place(client, &key).await?;
    let sets = placed_sets(state, organization, &assembly, &root).await?;
    let items = items_held(&assembly, &root, &sets)?;
    let item_points = item_points(state, client, organization, &items).await?;
    let item_maxima: Vec<_> = item_points.iter().map(|item| item.most).collect();
    let topics = topic_scores(client, (&assembly, &sets), &items, &item_maxima).await?;
    let maxima = Maxima::of(&assembly, &sets, &item_maxima);
    let points = PaperPoints::of(&assembly, &sets, &item_maxima);
    let mut refused = pass_scores_beyond(&assembly, &maxima);
    refused.extend(without_a_share(
        &assembly,
        &sets,
        &item_maxima,
        points.as_ref(),
    ));
    refused.extend(scores_beyond(&assembly, topics.as_ref()));
    if !refused.is_empty() {
        return Err(RequestError::Invalid(refused).into());
    }
    let (test, qti_identifier, mut topic_identifiers) = match target {
        Target::New(stated) => {
            let identifier = stated.unwrap_or_else(|| generated(&root));
            (None, identifier, TopicIdentifiers::default())
        }
        Target::NextVersion(test, identifier, topics) => (Some(test), identifier, topics),
    };
    if let Some(topics) = &topics {
        topic_identifiers.identify(&assembly, topics, earlier_identifiers);
    }
    let xml = qti_document::document(
        qti_identifier.clone(),
        &assembly,
        (&root.items, &sets),
        &maxima,
        topics.as_ref().map(|topics| (topics, &topic_identifiers)),
    );
    store(
        (state, client),
        authenticated,
        once,
        Document::of_test(test, &root.id, &qti_identifier, xml),
        async |transaction, (test, version)| {
            // Out of 100, every paper is worth the same.
            let unequal = points.as_ref().filter(|points| {
                assembly.score_scale == ScoreScale::Points && !points.sections.is_empty()
            });
            let assembled = AssembledVersion {
                version: i32::try_from(version).unwrap_or(i32::MAX),
                qti_identifier: qti_identifier.to_string(),
                assembly,
                topic_identifiers,
            };
            super::insert(transaction, organization, test, &assembled, unequal).await
        },
    )
    .await
}

/// The QTI identifiers that the test parts and sections of the earlier
/// versions of `target`, of `organization`, have. An examination names a score
/// or a test part by its identifier, so that of one removed is given to no
/// other.
async fn identifiers_before(
    state: &ApiState,
    organization: OrganizationId,
    target: &Target,
) -> Result<HashSet<String>, ApiError> {
    let Target::NextVersion(test, ..) = target else {
        return Ok(HashSet::new());
    };
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let identifiers = super::identifiers(&mut transaction, *test).await?;
    transaction.commit().await?;
    Ok(identifiers)
}

/// The items and the question sets of `assembly`, each by its place in it.
fn to_place(assembly: &Assembly) -> ToPlace {
    let mut to_place = ToPlace::default();
    for (pointer, section) in pointed(assembly) {
        match section {
            PartSection::Stated(section) => {
                for (place, item) in section.items.iter().enumerate() {
                    let pointer = format!("{pointer}/items/{place}");
                    to_place.item(pointer, item.item, item.version);
                }
            }
            PartSection::QuestionSet(set) => {
                to_place.question_set(pointer, set.question_set, set.version);
            }
        }
    }
    to_place
}

/// Each section of `assembly`, in order, with the JSON pointer that names it.
fn pointed(assembly: &Assembly) -> impl Iterator<Item = (String, &PartSection)> {
    assembly
        .parts
        .iter()
        .enumerate()
        .flat_map(|(part, stated)| {
            let sections = stated.sections.iter().enumerate();
            sections
                .map(move |(place, section)| (format!("/parts/{part}/sections/{place}"), section))
        })
}

/// The question sets of `assembly`, of `organization`, that `root` holds, in
/// its order.
///
/// # Errors
///
/// Refuses a section that is no question set, by its place in the assembly.
async fn placed_sets(
    state: &ApiState,
    organization: OrganizationId,
    assembly: &Assembly,
    root: &Root,
) -> Result<Vec<PlacedSet>, ApiError> {
    if root.sections.is_empty() {
        return Ok(Vec::new());
    }
    let version = |placed: &PlacedSection| (placed.section.to_string(), Some(placed.version));
    let versions: Vec<_> = root.sections.iter().map(version).collect();
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let mut held = question_sets::list(&mut transaction, &versions).await?;
    transaction.commit().await?;
    let pointers = pointed(assembly)
        .filter(|(_, section)| matches!(section, PartSection::QuestionSet(_)))
        .map(|(pointer, _)| pointer);
    let (mut sets, mut others) = (Vec::new(), Vec::new());
    for (placed, pointer) in root.sections.iter().zip(pointers) {
        match held.remove(placed.section.as_str()) {
            Some(stored) => sets.push(PlacedSet {
                path: placed.path.clone(),
                stored,
            }),
            None => others.push(InvalidField::new(
                format!("{pointer}/question_set"),
                "is no question set: the section was imported, or its last change was cut off, which \
                 changing it again mends",
            )),
        }
    }
    if others.is_empty() {
        Ok(sets)
    } else {
        Err(RequestError::Invalid(others).into())
    }
}

/// The item versions of the sections of `assembly`, in order, as `root` holds
/// them and as the question sets `sets` name theirs.
///
/// # Errors
///
/// Refuses more items than a test holds.
fn items_held(
    assembly: &Assembly,
    root: &Root,
    sets: &[PlacedSet],
) -> Result<Vec<ItemVersion>, ApiError> {
    let mut placed = root.items.iter();
    let mut sets = sets.iter().map(|set| &set.stored);
    let mut items = Vec::new();
    for section in assembly.sections() {
        match section {
            PartSection::Stated(section) => {
                let placed = placed.by_ref().take(section.items.len());
                items.extend(placed.map(|item| (item.item.clone(), item.version)));
            }
            PartSection::QuestionSet(_) => {
                let held = sets.next().into_iter().flat_map(StoredSet::items);
                items.extend(held.map(|(item, version)| (item.to_string().into(), version)));
            }
        }
    }
    if items.len() > MAX_ITEMS {
        let detail = format!(
            "must hold at most {MAX_ITEMS} items in all, those of its question sets among them, \
             and holds {}",
            items.len()
        );
        return Err(RequestError::Invalid(vec![InvalidField::new("/parts", detail)]).into());
    }
    Ok(items)
}

/// The scores by topic of `assembly`, which holds the question sets `sets`,
/// where candidates read them, by the topics that `client` reads of each of its
/// items, `items`, whose `SCORE`s declare `maxima`, both in its order.
///
/// # Errors
///
/// Refuses an assembly without a label for the items without a topic, when
/// it holds one.
async fn topic_scores(
    client: &Client,
    (assembly, sets): (&Assembly, &[PlacedSet]),
    items: &[ItemVersion],
    maxima: &[Option<f64>],
) -> Result<Option<TopicScores>, ApiError> {
    let shown = assembly.scores_shown.as_ref();
    let Some(stated) = shown.filter(|shown| shown.each == Some(ShownEach::Topic)) else {
        return Ok(None);
    };
    let named: BTreeSet<&str> = items.iter().map(|(item, _)| item.as_str()).collect();
    let named: Vec<&str> = named.into_iter().collect();
    let mut held: HashMap<String, Option<String>> = HashMap::new();
    for ids in named.chunks(MAX_IDS) {
        let query = ContentQuery {
            ids,
            ..ContentQuery::default()
        };
        let page = client.list_content(&query).await;
        let page = page.map_err(|error| kernel::failure(&error))?;
        let items = page.data.into_iter();
        held.extend(items.map(|item| (item.id.to_string(), item.topic)));
    }
    let topics: Vec<Option<String>> = items
        .iter()
        .map(|(item, _)| held.get(item.as_str()).cloned().flatten())
        .collect();
    let label = stated.without_topic_label.as_deref();
    let scores = TopicScores::of((assembly, sets), label, &topics, maxima).ok_or_else(|| {
        RequestError::Invalid(vec![InvalidField::new(
            "/scores_shown/without_topic_label",
            "is required, since an item has no topic",
        )])
    })?;
    Ok(Some(scores))
}

/// What refuses the scores that `assembly` shows its candidates, with those by
/// topic, `topics`, where these and whether they passed are more outcomes than
/// they read.
fn scores_beyond(assembly: &Assembly, topics: Option<&TopicScores>) -> Option<InvalidField> {
    assembly.scores_shown.as_ref()?;
    let of_sections = (assembly.sections())
        .filter(|section| assembly.shows_score_of(section))
        .count();
    let of_topics = topics.map_or(0, TopicScores::count);
    let read = 1 + usize::from(assembly.has_pass_mark()) + of_sections + of_topics;
    (read > MAX_OUTCOMES_READ).then(|| {
        InvalidField::new(
            "/scores_shown",
            format!("gives candidates {read} outcomes, and they read {MAX_OUTCOMES_READ} at most"),
        )
    })
}

/// The least scores of `assembly` that no candidate can reach, each above
/// the maximum of its score in `maxima`.
fn pass_scores_beyond(assembly: &Assembly, maxima: &Maxima) -> Vec<InvalidField> {
    let parts = assembly.parts.iter().zip(&maxima.parts).enumerate();
    let of_sections = parts.flat_map(|(place, (part, (_, of_sections)))| {
        let place = place.to_string();
        let sections = part.sections.iter().zip(of_sections).enumerate();
        sections.map(move |(section_place, (section, maximum))| {
            let section_place = section_place.to_string();
            let pointer = ["parts", &place, "sections", &section_place, "pass_score"];
            (json_pointer(&pointer), section.pass_score(), *maximum)
        })
    });
    [("/pass_score".to_owned(), assembly.pass_score, maxima.test)]
        .into_iter()
        .chain(of_sections)
        .filter_map(|(pointer, least, maximum)| {
            let maximum = maximum?;
            (least? > maximum).then(|| {
                InvalidField::new(
                    pointer,
                    format!("must be at most {maximum}, the most to reach"),
                )
            })
        })
        .collect()
}

/// What keeps the score of `assembly` from being out of 100, where it states
/// that: each item that declares no maximum, or else that a candidate could be
/// given items that hold no point together. The assembly holds the question
/// sets `sets`, the `SCORE`s of its items declare `maxima`, in its order, and
/// its papers are worth `points`, where every item declares one.
fn without_a_share(
    assembly: &Assembly,
    sets: &[PlacedSet],
    maxima: &[Option<f64>],
    points: Option<&PaperPoints>,
) -> Vec<InvalidField> {
    let mut refused = Vec::new();
    if assembly.score_scale == ScoreScale::Points {
        return refused;
    }
    let mut maxima = maxima.iter();
    let sections = pointed(assembly).zip(extents(assembly, sets));
    for ((pointer, section), (count, _)) in sections {
        for (place, maximum) in maxima.by_ref().take(count).enumerate() {
            if maximum.is_some() {
                continue;
            }
            refused.push(match section {
                PartSection::Stated(_) => InvalidField::new(
                    format!("{pointer}/items/{place}"),
                    "declares no maximum of its score, which a score out of 100 needs",
                ),
                PartSection::QuestionSet(_) => InvalidField::new(
                    format!("{pointer}/question_set"),
                    format!(
                        "holds an item, its /items/{place}, that declares no maximum of its score, \
                         which a score out of 100 needs"
                    ),
                ),
            });
        }
    }
    if points.is_some_and(|points| points.least <= 0.0) {
        refused.push(InvalidField::new(
            "/score_scale",
            "must be points, since a candidate could be given items that hold no point together",
        ));
    }
    refused
}
