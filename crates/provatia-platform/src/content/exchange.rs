//! Exchanging the questions of a test that is held as a document, one that was
//! imported or made from a template: which can be exchanged, and the next
//! version of the test, whose document is that of the version before but for
//! the items its places name and the question sets named (`specs/platform/item-bank`
//! "Exchanged questions").

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use provatia_api::{InvalidField, Members, RequestError, member};
use provatia_authoring::QuestionKind;
use provatia_authoring::templates::AnswerPoints;
use provatia_kernel_client::{
    self as kernel_client, Client, ContentDescription, ContentId, PinnedSection, QtiIdentifier,
};
use provatia_qti::Identifier;
use provatia_qti_package::{PackagePath, name_moved_documents, names_other_files, package_path};
use serde::Serialize;
use serde_json::json;
use utoipa::ToSchema;

use super::endpoints::{missing, read_failure, version};
use super::outlines::title_of;
use super::placing::{
    GivenPoints, MAX_ITEMS, MAX_SECTIONS, ToPlace, answer_points, in_words, item_points,
};
use super::questions::places::Place;
use super::questions::storing::{self, Target, Written};
use super::storing::earlier;
use super::superseded::{self, SupersededContent};
use super::test_assembly::endpoints::{Test, created_version};
use super::test_assembly::qti_document::SCORE;
use super::{ContentKind, question_sets, test_assembly};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::idempotency::{IdempotencyKey, Once};
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, Code, KernelProblems};
use crate::api::{Created, created, kernel};
use crate::database::organization_transaction;
use crate::id::{ItemId, OrganizationId, SectionId, TestId};
use crate::kernel::descriptions::ItemVersion;
use crate::state::ApiState;

/// The questions of a test.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct QuestionsOfTest {
    /// The number of the test's latest version, which holds them and which an
    /// exchange names.
    #[schema(minimum = 1)]
    version: u32,
    /// Its test parts, in order.
    parts: Vec<QuestionsOfPart>,
    /// The questions, passages, and question sets that it holds in an earlier
    /// version than the item bank has. The next version holds each passage of
    /// them in its latest, whatever is exchanged.
    superseded_content: Vec<SupersededContent>,
}

/// The questions of a test part.
#[derive(Debug, Serialize, ToSchema)]
struct QuestionsOfPart {
    /// The QTI identifier of the test part.
    identifier: String,
    /// Its title, or those of its outermost sections where it declares none.
    title: String,
    /// Its sections in document order, those that another holds after it.
    sections: Vec<QuestionsOfSection>,
}

/// The questions that a section holds itself.
#[derive(Debug, Serialize, ToSchema)]
struct QuestionsOfSection {
    /// The QTI identifier of the section.
    identifier: String,
    /// Its title.
    title: String,
    /// The questions, in order.
    questions: Vec<PlacedQuestion>,
}

/// A question in its place in a test.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct PlacedQuestion {
    /// The place: the QTI identifier of the item reference.
    place: String,
    /// The item's identifier in the kernel.
    #[schema(value_type = ItemId)]
    item: String,
    /// The version of the item that the test holds.
    #[schema(minimum = 1)]
    version: u32,
    /// The title of that version.
    title: String,
    /// The kinds of question it holds, in order of first use.
    question_kinds: Vec<QuestionKind>,
    /// The points it gives, where its `SCORE` declares a maximum.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    points: Option<f64>,
    /// What one answer to it gives, such as an option chosen or a gap filled:
    /// one range, or several, each once, where its parts score otherwise;
    /// absent where that is not known.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false)]
    answer_points: Vec<AnswerPoints>,
    /// Whether another can take its place. One of a question set cannot be
    /// exchanged, since the set stands whole in its version.
    exchangeable: bool,
}

/// An exchange of questions, as a request states it.
#[derive(Debug, ToSchema)]
struct QuestionExchange {
    /// The version of the test in which they are exchanged, its latest.
    #[schema(minimum = 1)]
    version: u32,
    /// The questions, each with the place it takes, at most 1,000; none only
    /// where it takes a question set in another version, or a passage of it has
    /// a later one.
    #[schema(max_items = 1000)]
    questions: Vec<ExchangedQuestion>,
    /// The question sets that it takes in another version, at most 100.
    #[schema(required = false, max_items = 100)]
    question_sets: Vec<ExchangedSet>,
}

/// A question that takes the place of another.
#[derive(Debug, ToSchema)]
struct ExchangedQuestion {
    /// The place, as the questions of the test name it.
    #[schema(value_type = String)]
    place: Identifier,
    /// The item that takes it.
    item: ItemId,
    /// The version of the item; its latest at that moment unless given.
    #[schema(minimum = 1, nullable = false)]
    version: Option<u32>,
}

/// A question set of the test in another version.
#[derive(Debug, ToSchema)]
struct ExchangedSet {
    /// The question set's identifier in the kernel, that of a section.
    question_set: SectionId,
    /// The number of the version that the test then holds.
    #[schema(minimum = 1)]
    version: u32,
}

/// A test whose questions were exchanged.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ExchangedTest {
    /// The test.
    #[serde(flatten)]
    test: Test,
    /// The places whose points could not be compared: the question before
    /// declares no maximum for its `SCORE`, or it or the new one does not show
    /// what one answer gives.
    unchecked_places: Vec<String>,
}

#[utoipa::path(
    get,
    path = "/tests/{test}/questions",
    operation_id = "list_test_questions",
    tag = "content",
    summary = "List the questions of a test that can be exchanged",
    description = "The questions that the latest version of an imported test, or of one made from a template, holds in \
                   each of its places, by test part and section, with their points, in the version the test holds: \
                   what an exchange of questions names; and what of the test has a later version. A page of \
                   instructions is no question, and is left out.",
    params(("test" = TestId, Path, description = "The test's identifier in the kernel")),
    responses(
        (status = 200, description = "The questions", body = QuestionsOfTest),
        (status = 409, description = "The test was assembled, so its assembly is revised instead: `test_assembled`; or it uses a file of its package, which its next version would lack, or is too large: `questions_not_exchangeable`"),
        KernelProblems,
    ),
    security(("staff_session" = ["content:read"]), ("platform_credential" = ["content:read"])),
)]
pub(crate) async fn list(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(test): PathId<TestId>,
) -> Result<Json<QuestionsOfTest>, ApiError> {
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let client = kernel::authorized(&state, organization, actor, Scope::ContentRead).await?;
    let held = exchangeable((&state, &client), organization, test, None).await?;
    let failed = |error| kernel::failure(&error);
    let superseded_content = superseded::list(&client, &held.test, held.version).await?;
    let items = held.own.values().chain(held.of_sets.values()).cloned();
    let of_items = state.descriptions.of_items(&client, organization, items);
    let of_items = of_items.await.map_err(failed)?;
    let question = |place: &QtiIdentifier| {
        let own = held.question_in(place.as_str());
        let pinned = own.or_else(|| held.of_sets.get(place.as_str()))?;
        let described = &of_items[pinned];
        let (item, version) = pinned;
        Some(PlacedQuestion {
            place: place.to_string(),
            item: item.to_string(),
            version: *version,
            title: described.title.clone(),
            question_kinds: QuestionKind::of_content(&described.interactions),
            points: described.outcome(SCORE).and_then(|score| score.maximum),
            answer_points: answer_points(&described.answer_scores),
            exchangeable: own.is_some(),
        })
    };
    let structure = held.described.structure.iter();
    let parts = structure
        .flat_map(|structure| &structure.parts)
        .map(|part| {
            let sections = part.sections.iter().map(|section| QuestionsOfSection {
                identifier: section.identifier.to_string(),
                title: section.title.clone(),
                questions: section
                    .item_references
                    .iter()
                    .filter_map(question)
                    .collect(),
            });
            QuestionsOfPart {
                identifier: part.identifier.to_string(),
                title: title_of(part),
                sections: sections.collect(),
            }
        });
    Ok(Json(QuestionsOfTest {
        version: held.version,
        parts: parts.collect(),
        superseded_content,
    }))
}

#[utoipa::path(
    post,
    path = "/tests/{test}/question-exchanges",
    operation_id = "exchange_questions",
    tag = "content",
    summary = "Exchange questions of a test",
    description = "Creates the next version of an imported test, or of one made from a template, in which the items \
                   named stand in the places named, and which holds the question sets named in their versions and \
                   each passage in the latest that the questions about it find. Everything else is as in the version \
                   before, the weight and the time of each place included. A question gives the points of the one \
                   whose place it takes, and a question set those of its version before; where \
                   that one declares no maximum, or one of the two does not show what one answer gives, the \
                   answer names the place in `unchecked_places`.",
    params(
        ("test" = TestId, Path, description = "The test's identifier in the kernel"),
        IdempotencyKey,
    ),
    request_body(content = QuestionExchange, content_type = "application/json"),
    responses(
        (status = 201, description = "The test as of the version, or of the one the first request with the idempotency key created", body = ExchangedTest, headers(("Location" = String, description = "The path of the version created"))),
        (status = 404, description = "No test of the item bank has the identifier, or it has no such version: `not_found`"),
        (status = 409, description = "The test has a later version than the one named: `test_changed`; it was assembled, so its assembly is revised instead: `test_assembled`; or it uses a file of its package, which its next version would lack, or is too large: `questions_not_exchangeable`"),
        (status = 422, description = "The body is invalid, or names a place the test lacks, an item or a version the item bank lacks, or a question of other points: `invalid_request`; the kernel refused the test: `invalid_content`"),
        KernelProblems,
    ),
    security(("staff_session" = ["content:write"]), ("platform_credential" = ["content:write"])),
)]
pub(crate) async fn exchange(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    named: Result<PathId<TestId>, ApiError>,
    key: IdempotencyKey,
    mut members: Members<ApiError>,
) -> Result<Created<ExchangedTest>, ApiError> {
    let PathId(test) = named?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let client = kernel::authorized(&state, organization, actor, Scope::ContentWrite).await?;
    let once = key.of(members.fingerprint("exchange questions", &[test.uuid().as_bytes()]));
    let stated = stated(&mut members);
    let exchange = members.finish(stated)?;
    let questions = &exchange.questions;
    let repeated = earlier(&state, organization, &once).await?;
    let asked = (&state, &client);
    let held = exchangeable(asked, organization, test, Some(exchange.version)).await?;
    let before = held.in_places(&exchange)?;
    let before = item_points(&state, &client, organization, &before).await?;
    let stored = match repeated {
        Some(stored) => stored,
        None => {
            store(
                asked,
                &authenticated,
                &once,
                (test, &held),
                (&exchange, &before),
            )
            .await?
        }
    };
    let (test, version): (TestId, u32) = stored;
    // Of the version created, so that a repeated request names the same.
    let placed = client.get_content_as_of(&held.test, version).await;
    let placed = placed.map_err(|error| kernel::failure(&error))?.items;
    let mut placed: HashMap<String, ItemVersion> = placed
        .into_iter()
        .flatten()
        .map(|item| (item.reference, (item.item, item.version)))
        .collect();
    let after = questions
        .iter()
        .filter_map(|question| placed.remove(question.place.as_str()));
    let after = after.collect::<Vec<_>>();
    let after = item_points(&state, &client, organization, &after).await?;
    let is_unknown = |given: &GivenPoints| given.answer_points.is_empty();
    let unchecked = questions.iter().zip(before.iter().zip(&after));
    let unchecked = unchecked.filter(|(_, (before, after))| {
        before.most.is_none() || is_unknown(before) || is_unknown(after)
    });
    let exchanged = ExchangedTest {
        test: created_version(asked, organization, (test, version)).await?,
        unchecked_places: unchecked
            .map(|(question, _)| question.place.to_string())
            .collect(),
    };
    Ok(created(
        format!("/v1/content/{test}/versions/{version}"),
        exchanged,
    ))
}

/// The exchange that `members` hold.
fn stated(members: &mut Members<ApiError>) -> Option<QuestionExchange> {
    let of_test = members.required("version", version);
    let questions = members.required_each("questions", 0..=MAX_ITEMS, |entry| {
        let place = entry.required("place", member::parsed);
        let item = entry.required("item", member::identifier);
        let version = entry.optional("version", version);
        Some(ExchangedQuestion {
            place: place?,
            item: item?,
            version,
        })
    });
    let question_sets = members.optional_each("question_sets", 0..=MAX_SECTIONS, |entry| {
        let question_set = entry.required("question_set", member::identifier);
        let version = entry.required("version", version);
        Some(ExchangedSet {
            question_set: question_set?,
            version: version?,
        })
    });
    Some(QuestionExchange {
        version: of_test?,
        questions: questions?,
        question_sets: question_sets.unwrap_or_default(),
    })
}

/// A version of a test whose questions can be exchanged.
struct Exchangeable {
    /// The test, as the kernel identifies it.
    test: kernel_client::TestId,
    /// The number of the version.
    version: u32,
    /// The place of its document.
    place: Place,
    document: String,
    /// What the kernel says of it.
    described: Arc<ContentDescription>,
    /// The item version in each place of its own document, in an order that a
    /// repeat of a request finds again.
    own: BTreeMap<String, ItemVersion>,
    /// The item version in each place of its question sets.
    of_sets: HashMap<String, ItemVersion>,
    /// The version of each of its question sets, with the path by which the
    /// document refers to it.
    sets: Vec<PinnedSection>,
}

impl Exchangeable {
    /// The path of its document.
    fn path(&self) -> Result<PackagePath, ApiError> {
        package_path(&self.place.path).ok_or_else(|| self.unreadable())
    }

    /// The failure of reading what the kernel holds as its document.
    fn unreadable(&self) -> ApiError {
        ApiError::internal(
            "the kernel holds a test whose document is not read",
            [("test", json!(self.test))],
        )
    }

    /// The item version in `place` of its own document, unless that stands for
    /// no question, as a page of instructions.
    fn question_in(&self, place: &str) -> Option<&ItemVersion> {
        let held = self.own.get(place);
        let questions = self.described.questions.as_ref();
        held.filter(|_| questions.and_then(|questions| questions.get(place)) != Some(&0))
    }

    /// The version of the question set `exchanged` that it holds.
    fn set(&self, exchanged: &ExchangedSet) -> Option<&PinnedSection> {
        let section = exchanged.question_set.to_string();
        (self.sets.iter()).find(|set| set.section.as_str() == section)
    }

    /// The item version in the place of each question of `exchange`.
    ///
    /// # Errors
    ///
    /// Refuses a place named twice, one of a question set, and one the test
    /// does not have, and a question set that it does not hold.
    fn in_places(&self, exchange: &QuestionExchange) -> Result<Vec<ItemVersion>, ApiError> {
        let mut named = HashSet::new();
        let (mut held, mut refused) = (Vec::new(), Vec::new());
        for (index, question) in exchange.questions.iter().enumerate() {
            let place = question.place.as_str();
            let detail = if !named.insert(place) {
                "is a place named before".to_owned()
            } else if let Some(version) = self.question_in(place) {
                held.push(version.clone());
                continue;
            } else if self.of_sets.contains_key(place) {
                "is a place of a question set, which stands whole in its version".to_owned()
            } else {
                format!(
                    "is the place of no question of version {} of the test",
                    self.version
                )
            };
            refused.push(InvalidField::new(
                format!("/questions/{index}/place"),
                detail,
            ));
        }
        for (index, set) in exchange.question_sets.iter().enumerate() {
            let before = &exchange.question_sets[..index];
            let detail = if self.set(set).is_none() {
                format!("is no question set of version {} of the test", self.version)
            } else if before
                .iter()
                .any(|one| one.question_set == set.question_set)
            {
                "is a question set named before".to_owned()
            } else {
                continue;
            };
            let pointer = format!("/question_sets/{index}/question_set");
            refused.push(InvalidField::new(pointer, detail));
        }
        if refused.is_empty() {
            Ok(held)
        } else {
            Err(RequestError::Invalid(refused).into())
        }
    }
}

/// Version `version` of `test` of `organization`, or its latest without one,
/// read with `client`, as one whose questions can be exchanged.
///
/// # Errors
///
/// Answers 404 for what the item bank does not hold, and 409 for a test that
/// was assembled and for one whose next version would lack what it uses.
async fn exchangeable(
    (state, client): (&ApiState, &Client),
    organization: OrganizationId,
    test: TestId,
    version: Option<u32>,
) -> Result<Exchangeable, ApiError> {
    let content = ContentId::from(test.to_string());
    let id = kernel_client::TestId::from(test.to_string());
    let held = match version {
        None => client.get_content(&id).await,
        Some(version) => client.get_content_as_of(&id, version).await,
    }
    .map_err(|error| match version {
        None => missing(&error, &content),
        Some(version) => read_failure(&error, &content, version),
    })?;
    let version = |set: &PinnedSection| (set.section.to_string(), Some(set.version));
    let sections = held.sections.unwrap_or_default();
    let sets: Vec<(String, Option<u32>)> = sections.iter().map(version).collect();
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let assembled = test_assembly::load(&mut transaction, test, None).await?;
    let written = question_sets::list(&mut transaction, &sets).await?;
    transaction.commit().await?;
    if assembled.is_some() {
        return Err(ApiError::new(
            Code::TestAssembled,
            format!("the test {test} was assembled, so its assembly is revised"),
        ));
    }
    let refused = |why: &str| {
        let detail = format!("the questions of the test {test} cannot be exchanged: {why}");
        ApiError::new(Code::QuestionsNotExchangeable, detail)
    };
    if !sets.iter().all(|(set, _)| written.contains_key(set)) {
        return Err(refused("it refers to a section of its package"));
    }
    let document = client.read_content_version(&id, held.version).await;
    let document = document.map_err(|error| read_failure(&error, &content, held.version))?;
    let described = state
        .descriptions
        .of_test(client, organization, (&id, held.version));
    let described = described.await.map_err(|error| kernel::failure(&error))?;
    let pinned = held.items.into_iter().flatten();
    let mut held = Exchangeable {
        test: id,
        version: held.version,
        place: Place::of_kernel(held.root, held.path, held.qti_identifier)?,
        document,
        described,
        own: BTreeMap::new(),
        of_sets: pinned
            .map(|item| (item.reference, (item.item, item.version)))
            .collect(),
        sets: sections,
    };
    let path = held.path()?;
    match names_other_files(&held.document, &path) {
        Ok(false) => {}
        Ok(true) => return Err(refused("it uses a file of its package")),
        Err(_) => return Err(held.unreadable()),
    }
    let mut references = Vec::new();
    name_moved_documents(&held.document, &path, |identifier, _| {
        references.push(identifier.to_owned());
        None
    })
    .map_err(|_| held.unreadable())?;
    // A reference to a question set is none of the places.
    let places = references.into_iter();
    held.own = places
        .filter_map(|place| held.of_sets.remove_entry(&place))
        .collect();
    if held.own.len() > MAX_ITEMS {
        return Err(refused("it names more than 1,000 questions"));
    }
    Ok(held)
}

/// Stores the version after `held` of `test`, in which the questions of
/// `exchange` stand in their places, whose questions give what `before` says,
/// and its question sets in their versions, once for the request `once` of
/// `authenticated`, asking the kernel with `client`.
///
/// # Errors
///
/// Refuses an exchange that changes nothing, a question or a version of a
/// question set that the item bank lacks, one that gives other points, for the
/// whole or for one answer, and what the kernel refuses; and answers 409 when
/// the test has a later version.
async fn store(
    asked: (&ApiState, &Client),
    authenticated: &Authenticated,
    once: &Once,
    (test, held): (TestId, &Exchangeable),
    (exchange, before): (&QuestionExchange, &[GivenPoints]),
) -> Result<(TestId, u32), ApiError> {
    let organization = authenticated.organization();
    let QuestionExchange {
        questions,
        question_sets: sets,
        ..
    } = exchange;
    if questions.is_empty() && sets.is_empty() {
        let superseded = superseded::list(asked.1, &held.test, held.version).await?;
        if !(superseded.iter()).any(|content| content.kind == ContentKind::Stimulus) {
            let detail = "must hold an entry, since no passage of the test has a later version";
            return Err(
                RequestError::Invalid(vec![InvalidField::new("/questions", detail)]).into(),
            );
        }
    }
    let key = once.kernel_key(organization, "exchange root");
    let mut to_place = ToPlace::default();
    let mut places = Vec::with_capacity(held.own.len());
    for (index, question) in questions.iter().enumerate() {
        let pointer = format!("/questions/{index}/item");
        to_place.item(pointer, question.item, question.version);
        places.push(question.place.as_str());
    }
    let exchanged: HashSet<&str> = places.iter().copied().collect();
    // What stays is of the version that the request names.
    let stays = || "/version".to_owned();
    for (place, (item, version)) in &held.own {
        if !exchanged.contains(place.as_str()) {
            to_place.item(stays(), item, Some(*version));
            places.push(place);
        }
    }
    for set in &held.sets {
        let mut stated = sets.iter().zip(0..);
        let stated = stated.find(|(one, _)| one.question_set.to_string() == set.section.as_str());
        let (pointer, version) = stated.map_or_else(
            || (stays(), set.version),
            |(one, index)| (format!("/question_sets/{index}/version"), one.version),
        );
        to_place.question_set(pointer, &set.section, Some(version));
    }
    let root = to_place.place(asked.1, &key).await?;
    let given = root.items.iter().take(questions.len());
    let given = given.map(|placed| (placed.item.clone(), placed.version));
    let given: Vec<ItemVersion> = given.collect();
    let given = item_points(asked.0, asked.1, organization, &given).await?;
    let mut refused: Vec<InvalidField> = (given.iter().zip(before).enumerate())
        .filter_map(|(index, (given, before))| {
            let (detail, before) = other_points(given, before)?;
            let detail = format!("{detail}, and the question in its place gives {before}");
            Some(InvalidField::new(
                format!("/questions/{index}/item"),
                detail,
            ))
        })
        .collect();
    refused.extend(other_sets(asked.0, organization, held, sets).await?);
    if !refused.is_empty() {
        return Err(RequestError::Invalid(refused).into());
    }
    let items: HashMap<&str, _> = places.into_iter().zip(&root.items).collect();
    let sets = held.sets.iter().zip(&root.sections);
    let sets: HashMap<&str, &str> = sets
        .map(|(set, placed)| (set.path.as_str(), placed.path.as_str()))
        .collect();
    let document = name_moved_documents(&held.document, &held.path()?, |identifier, named| {
        let item = items.get(identifier).map(|item| item.path.as_str());
        package_path(item.or_else(|| sets.get(named.as_str()).copied())?)
    })
    .map_err(|_| held.unreadable())?;
    let place = Place {
        root: root.id,
        ..held.place.clone()
    };
    let target = Target::NextVersion(test, place);
    let written = Written::ExchangedTest(&document, held.version);
    let (stored, _) = storing::store(asked, authenticated, once, (written, target)).await?;
    Ok(stored)
}

/// In words, what `given` gives, and what `before` does, where the one cannot
/// take the place of the other for that.
fn other_points(given: &GivenPoints, before: &GivenPoints) -> Option<(String, String)> {
    let (answers, answers_before) = (&given.answer_points, &before.answer_points);
    match (given.most, before.most) {
        (None, Some(before)) => Some((
            "declares no maximum for its score".to_owned(),
            before.to_string(),
        )),
        (Some(given), Some(before)) if given.total_cmp(&before).is_ne() => {
            Some((format!("gives {given} points"), before.to_string()))
        }
        _ if answers.is_empty()
            || answers_before.is_empty()
            || AnswerPoints::are_alike(answers, answers_before) =>
        {
            None
        }
        _ => Some((
            format!("gives {} for one answer", in_words(answers)),
            in_words(answers_before),
        )),
    }
}

/// What refuses `sets`, question sets that `held`, of `organization`, is to
/// hold in the versions they name: each that is no question set there, and
/// each that gives other points than in the version it holds.
async fn other_sets(
    state: &ApiState,
    organization: OrganizationId,
    held: &Exchangeable,
    sets: &[ExchangedSet],
) -> Result<Vec<InvalidField>, ApiError> {
    let stated = sets.iter();
    let stated = stated.map(|set| (set.question_set.to_string(), set.version));
    let stated: Vec<(String, u32)> = stated.collect();
    let before = sets.iter().filter_map(|set| held.set(set));
    let before = before.map(|set| (set.section.to_string(), set.version));
    let before: Vec<(String, u32)> = before.collect();
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let given = question_sets::points_of(&mut transaction, &stated).await?;
    let before = question_sets::points_of(&mut transaction, &before).await?;
    transaction.commit().await?;
    let refused = stated.iter().enumerate().filter_map(|(index, (set, _))| {
        let detail = match given.get(set) {
            None => "is no version of a question set that a test can hold".to_owned(),
            Some(given) => {
                let (detail, before) = other_points(given, &before[set])?;
                format!("{detail}, and the version that the test holds gives {before}")
            }
        };
        let pointer = format!("/question_sets/{index}/version");
        Some(InvalidField::new(pointer, detail))
    });
    Ok(refused.collect())
}
