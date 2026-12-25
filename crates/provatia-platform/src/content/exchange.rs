//! Exchanging the questions of a test that is held as a document, one that was
//! imported or made from a template: which can be exchanged, and the next
//! version of the test, whose document is that of the version before but for
//! the items its places name (`specs/platform/item-bank` "Exchanged
//! questions").

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use provatia_api::{InvalidField, Members, RequestError, member};
use provatia_kernel_client::{
    self as kernel_client, Client, ContentDescription, PlacedSection, QtiIdentifier, ResourceId,
};
use provatia_qti::Identifier;
use provatia_qti_package::{PackagePath, name_moved_documents, names_other_files, package_path};
use serde::Serialize;
use serde_json::json;
use utoipa::ToSchema;

use super::endpoints::{missing, read_failure, version};
use super::question_kind::QuestionKind;
use super::questions::places::Place;
use super::questions::storing::{self, Target, Written};
use super::test_assembly::endpoints::{Test, read};
use super::test_assembly::qti_document::SCORE;
use super::test_storing::{MAX_ITEMS, ToPlace};
use super::{previews, question_sets, test_assembly};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::idempotency::{IdempotencyKey, Once};
use crate::api::path_id::PathId;
use crate::api::problem::{
    ApiError, Code, ContentReadProblems, ContentWriteChangeProblems, KernelProblems, Problem,
};
use crate::api::{Created, created, kernel};
use crate::database::organization_transaction;
use crate::id::{ItemId, OrganizationId, TestId};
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
}

/// The questions of a test part.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct QuestionsOfPart {
    /// The QTI identifier of the test part.
    identifier: String,
    /// Its title, when it declares one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    title: Option<String>,
    /// Its sections in document order, those that another holds after it.
    sections: Vec<QuestionsOfSection>,
}

/// The questions that a section holds itself.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct QuestionsOfSection {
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
    /// Whether another can take its place. One of a question set cannot be
    /// exchanged, since the set stands whole in its version.
    exchangeable: bool,
}

/// An exchange of questions, as a request states it.
#[derive(Debug, ToSchema)]
pub(crate) struct QuestionExchange {
    /// The version of the test in which they are exchanged, its latest.
    #[schema(minimum = 1)]
    version: u32,
    /// The questions, each with the place it takes, at most 1,000.
    #[schema(min_items = 1, max_items = 1000)]
    questions: Vec<ExchangedQuestion>,
}

/// A question that takes the place of another.
#[derive(Debug, ToSchema)]
pub(crate) struct ExchangedQuestion {
    /// The place, as the questions of the test name it.
    #[schema(value_type = String)]
    place: Identifier,
    /// The item that takes it.
    item: ItemId,
    /// The version of the item; its latest at that moment unless given.
    #[schema(minimum = 1, nullable = false)]
    version: Option<u32>,
}

/// A test whose questions were exchanged.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ExchangedTest {
    /// The test.
    #[serde(flatten)]
    test: Test,
    /// The places whose question before declares no maximum for its `SCORE`,
    /// so that the points of the new one could not be compared with it.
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
                   what an exchange of questions names.",
    params(("test" = TestId, Path, description = "The test's identifier in the kernel")),
    responses(
        (status = 200, description = "The questions", body = QuestionsOfTest),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ContentReadProblems,
        (status = 404, description = "No test of the item bank has the identifier: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The test was assembled, so its assembly is revised instead: `test_assembled`; or it uses a file of its package, which its next version would lack, or is too large: `questions_not_exchangeable`", body = Problem, content_type = "application/problem+json"),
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
                title: part.title.clone(),
                sections: sections.collect(),
            }
        });
    Ok(Json(QuestionsOfTest {
        version: held.version,
        parts: parts.collect(),
    }))
}

#[utoipa::path(
    post,
    path = "/tests/{test}/question-exchanges",
    operation_id = "exchange_questions",
    tag = "content",
    summary = "Exchange questions of a test",
    description = "Creates the next version of an imported test, or of one made from a template, in which the items \
                   named stand in the places named. Everything else is as in the version before, the weight and the \
                   time of each place included. A question gives the points of the one whose place it takes; where \
                   that one declares no maximum, the answer names the place in `unchecked_places`.",
    params(
        ("test" = TestId, Path, description = "The test's identifier in the kernel"),
        IdempotencyKey,
    ),
    request_body(content = QuestionExchange, content_type = "application/json"),
    responses(
        (status = 201, description = "The test, as of its latest version, the one created by this request or the first with the idempotency key unless another was created since", body = ExchangedTest, headers(("Location" = String, description = "The path of the version created"))),
        (status = 400, description = "The path cannot be decoded, or the body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ContentWriteChangeProblems,
        (status = 404, description = "No test of the item bank has the identifier, or it has no such version: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The test has a later version than the one named: `test_changed`; it was assembled, so its assembly is revised instead: `test_assembled`; or it uses a file of its package, which its next version would lack, or is too large: `questions_not_exchangeable`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than 2 MiB: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not `application/json`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The body is invalid, or names a place the test lacks, an item or a version the item bank lacks, or a question of other points: `invalid_request`; the kernel refused the test: `invalid_content`; or the `Idempotency-Key` header names another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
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
    let QuestionExchange { version, questions } = members.finish(stated)?;
    let earlier = storing::earlier(&state, organization, &once).await?;
    let asked = (&state, &client);
    let held = exchangeable(asked, organization, test, Some(version)).await?;
    let before = points(asked, organization, held.in_places(&questions)?).await?;
    let stored = match earlier {
        Some(stored) => stored,
        None => {
            store(
                asked,
                &authenticated,
                &once,
                (test, &held),
                (&questions, &before),
            )
            .await?
        }
    };
    let unchecked = questions.iter().zip(before);
    let unchecked = unchecked.filter(|(_, points)| points.is_none());
    let exchanged = ExchangedTest {
        test: read(&state, &client, organization, test, None).await?,
        unchecked_places: unchecked
            .map(|(question, _)| question.place.to_string())
            .collect(),
    };
    let (test, version): (TestId, u32) = stored;
    Ok(created(
        format!("/v1/content/{test}/versions/{version}"),
        exchanged,
    ))
}

/// The exchange that `members` hold.
fn stated(members: &mut Members<ApiError>) -> Option<QuestionExchange> {
    let of_test = members.required("version", version);
    let questions = members.required_each("questions", 1..=MAX_ITEMS, |entry| {
        let place = entry.required("place", member::parsed);
        let item = entry.required("item", member::identifier);
        let version = entry.optional("version", version);
        Some(ExchangedQuestion {
            place: place?,
            item: item?,
            version,
        })
    });
    Some(QuestionExchange {
        version: of_test?,
        questions: questions?,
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
    /// Its document.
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
    sets: Vec<PlacedSection>,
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
        held.filter(|_| self.described.questions.get(place) != Some(&0))
    }

    /// The item version in the place of each of `questions`.
    ///
    /// # Errors
    ///
    /// Refuses a place named twice, one of a question set, and one the test
    /// does not have.
    fn in_places(&self, questions: &[ExchangedQuestion]) -> Result<Vec<ItemVersion>, ApiError> {
        let mut named = HashSet::new();
        let (mut held, mut refused) = (Vec::new(), Vec::new());
        for (index, question) in questions.iter().enumerate() {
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
    let content = ResourceId::from(test.to_string());
    let id = kernel_client::TestId::from(test.to_string());
    let held = match version {
        None => client.get_test(&id).await,
        Some(version) => client.get_test_as_of(&id, version).await,
    }
    .map_err(|error| match version {
        None => missing(&error, &content),
        Some(version) => read_failure(&error, &content, version),
    })?;
    if previews::is_name(&held.qti_identifier) {
        return Err(ApiError::not_found(format!("{test} is of a preview")));
    }
    let version = |set: &PlacedSection| (set.section.to_string(), Some(set.version));
    let sets: Vec<(String, Option<u32>)> = held.sections.iter().map(version).collect();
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
    let document = client.read_test_version(&id, held.version).await;
    let document = document
        .map_err(|error| read_failure(&error, &content, held.version))?
        .and_then(|document| String::from_utf8(document).ok())
        .ok_or_else(|| refused("its document is longer than 2 MiB"))?;
    let described = state
        .descriptions
        .of_test(client, organization, (&id, held.version));
    let described = described.await.map_err(|error| kernel::failure(&error))?;
    let pinned = held.items.into_iter();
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
        sets: held.sections,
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

/// The points that each of `items`, of `organization`, gives, read with
/// `client`: the maximum its `SCORE` declares, if any.
async fn points(
    (state, client): (&ApiState, &Client),
    organization: OrganizationId,
    items: Vec<ItemVersion>,
) -> Result<Vec<Option<f64>>, ApiError> {
    let described = state
        .descriptions
        .of_items(client, organization, items.iter().cloned())
        .await
        .map_err(|error| kernel::failure(&error))?;
    let maximum = |item| described[item].outcome(SCORE)?.maximum;
    Ok(items.iter().map(maximum).collect())
}

/// Stores the version after `held` of `test`, in which `questions` stand in
/// their places, whose questions give the points `before`, once for the
/// request `once` of `authenticated`, asking the kernel with `client`.
///
/// # Errors
///
/// Refuses a question the item bank lacks, one that gives other points, and
/// what the kernel refuses; and answers 409 when the test has a later version.
async fn store(
    asked: (&ApiState, &Client),
    authenticated: &Authenticated,
    once: &Once,
    (test, held): (TestId, &Exchangeable),
    (questions, before): (&[ExchangedQuestion], &[Option<f64>]),
) -> Result<(TestId, u32), ApiError> {
    let organization = authenticated.organization();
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
        to_place.question_set(stays(), &set.section, Some(set.version));
    }
    let root = to_place.place(asked.1, &key).await?;
    let given = root.items.iter().take(questions.len());
    let given = given.map(|placed| (placed.item.clone(), placed.version));
    let given = points(asked, organization, given.collect()).await?;
    let mut refused = Vec::new();
    for (index, (given, before)) in given.iter().zip(before).enumerate() {
        let Some(before) = before else { continue };
        let detail = match given {
            Some(given) if given.total_cmp(before).is_eq() => continue,
            Some(given) => format!("gives {given} points"),
            None => "declares no maximum for its score".to_owned(),
        };
        refused.push(InvalidField::new(
            format!("/questions/{index}/item"),
            format!("{detail}, and the question in its place gives {before}"),
        ));
    }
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
