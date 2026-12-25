//! The content objects of the item bank, listed, retrieved, read, and
//! described through the kernel.

use std::collections::{HashMap, HashSet};

use axum::Json;
use axum::body::Body;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::HeaderName;
use axum::http::header::CONTENT_TYPE;
use futures_util::{StreamExt, TryStreamExt, stream};
use provatia_api::{InvalidField, Page, PageQuery, Tagged, base32_decode, member};
use provatia_authoring::{Interactions, QuestionKind};
use provatia_kernel_client::{
    Client, ContentObject, ContentOrder, ContentQuery, Cursor, ProblemCode, QtiIdentifier,
    ResourceId,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::item_faults::{CompanionMaterial, KeyFault, UnmatchedKey};
use super::test_assembly::NavigationMode;
use super::topics::UpdateContent;
use super::{ContentKind, previews, question_sets, readings};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::problem::{ApiError, KernelProblems};
use crate::api::{filter_text, kernel};
use crate::database::organization_transaction;
use crate::kernel::REQUESTS_AT_ONCE;
use crate::state::ApiState;

/// The media type of a QTI document.
const XML: &str = "application/xml";

/// A content object of the item bank, as of its latest version.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct Content {
    /// Its identifier in the kernel, with the prefix of its kind.
    id: String,
    /// Its kind.
    kind: ContentKind,
    /// The QTI identifier of its latest version.
    qti_identifier: String,
    /// The title of its latest version.
    title: String,
    /// The number of its latest version: its versions are numbered from 1
    /// to it.
    #[schema(minimum = 1)]
    version: u32,
    /// The topic of an item that has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    pub(super) topic: Option<String>,
    /// When it was created.
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}

/// A content object as a list shows it.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ListedContent {
    #[serde(flatten)]
    content: Content,
    /// The kinds of question an item's latest version holds, in order of
    /// first use; absent for content of another kind.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    question_kinds: Option<Vec<QuestionKind>>,
    /// The points that the latest version of an item gives at most, where it
    /// declares them; those that the items of a question set's latest version
    /// give together, where it presents all of them and each declares its
    /// own; absent otherwise, and for content of another kind.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    points: Option<f64>,
}

impl Content {
    /// The content object of `kind` that `held`, as the kernel holds it, is.
    pub(crate) fn new(kind: ContentKind, held: ContentObject) -> Self {
        Self {
            id: held.id.to_string(),
            kind,
            qti_identifier: held.qti_identifier,
            title: held.title,
            version: held.version,
            topic: held.topic,
            created_at: held.created_at,
        }
    }
}

/// The content objects a list is limited to.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct ContentFilter {
    /// Only the content objects of these identifiers, up to 100 separated by
    /// commas; one of an object the item bank does not have finds nothing.
    #[param(nullable = false)]
    ids: Option<String>,
    /// Only content objects of this kind.
    #[param(value_type = Option<ContentKind>, nullable = false)]
    kind: Option<String>,
    /// Only content objects whose latest version's title contains this
    /// text, compared without regard to case.
    #[param(nullable = false)]
    title: Option<String>,
    /// Only items that hold a question of this kind.
    #[param(value_type = Option<QuestionKind>, nullable = false)]
    question_kind: Option<String>,
    /// Only items of this topic, compared without regard to case or to
    /// white space around it.
    #[param(nullable = false)]
    topic: Option<String>,
}

/// The filters of a list of content, each valid.
struct CheckedFilter {
    ids: Option<String>,
    kind: Option<ContentKind>,
    title: Option<String>,
    question_kind: Option<QuestionKind>,
    topic: Option<String>,
}

impl ContentFilter {
    /// The filters asked for, or each invalid parameter.
    fn check(self) -> Result<CheckedFilter, Vec<InvalidField>> {
        let kind = self
            .kind
            .map(|kind| member::enumerated::<ContentKind>(&Value::from(kind)))
            .transpose()
            .map_err(|detail| InvalidField::new("kind", detail));
        let question_kind = self
            .question_kind
            .map(|kind| member::enumerated::<QuestionKind>(&Value::from(kind)))
            .transpose()
            .map_err(|detail| InvalidField::new("question_kind", detail));
        let title = filter_text("title", self.title.as_deref());
        let topic = filter_text("topic", self.topic.as_deref());
        let ids = self.ids.as_deref().map_or(Ok(()), check_ids);
        match (ids, kind, question_kind, title, topic) {
            (Ok(()), Ok(kind), Ok(question_kind), Ok(()), Ok(())) => Ok(CheckedFilter {
                ids: self.ids,
                kind,
                title: self.title,
                question_kind,
                topic: self.topic,
            }),
            (ids, kind, question_kind, title, topic) => {
                let refused = [
                    ids.err(),
                    kind.err(),
                    title.err(),
                    question_kind.err(),
                    topic.err(),
                ];
                Err(refused.into_iter().flatten().collect())
            }
        }
    }
}

/// The most identifiers a list is limited to at once, as many as the kernel
/// takes.
const MAX_IDS: usize = 100;

/// Refuses `ids`, separated by commas, where one is not written as the
/// identifier of a content object, or they are more than [`MAX_IDS`].
fn check_ids(ids: &str) -> Result<(), InvalidField> {
    let is_written = |id: &str| {
        let kind = ContentKind::of(&ResourceId::from(id.to_owned()));
        let number = id
            .split_once('_')
            .and_then(|(_, number)| base32_decode(number));
        kind.is_some() && number.is_some()
    };
    let refused = |detail| Err(InvalidField::new("ids", detail));
    if ids.split(',').count() > MAX_IDS {
        return refused(format!("names more than {MAX_IDS} content objects"));
    }
    match ids.split(',').find(|id| !is_written(id)) {
        Some(other) => refused(format!(
            "names {other}, which is no identifier of a content object"
        )),
        None => Ok(()),
    }
}

#[utoipa::path(
    get,
    path = "/content",
    operation_id = "list_content",
    tag = "content",
    summary = "List the item bank",
    description = "The items, tests, sections, and stimuli of the organisation's tenant in the kernel, newest first, \
                   a page at a time, limited to those the filters given match.",
    params(ContentFilter, PageQuery),
    responses(
        (status = 200, description = "A page of the item bank", body = Page<ListedContent>),
        (status = 422, description = "An identifier is none of a content object, the kind or the question kind is none of the kinds, the title or the topic holds a control character, or the limit or the cursor is invalid: `invalid_request`"),
        KernelProblems,
    ),
    security(("staff_session" = ["content:read"]), ("platform_credential" = ["content:read"])),
)]
pub(crate) async fn list(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    filter: Result<Query<ContentFilter>, QueryRejection>,
    page: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Page<ListedContent>>, ApiError> {
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let client = kernel::authorized(&state, organization, actor, Scope::ContentRead).await?;
    let (page, filter) = page?.0.validate_with(filter?.0.check())?;
    let cursor = page.cursor().map(Cursor::from);
    let interactions = filter.question_kind.map(QuestionKind::interactions);
    let (among, except): (Vec<&str>, Vec<&str>) = match &interactions {
        Some(Interactions::Among(names)) => (names.iter().map(String::as_str).collect(), vec![]),
        Some(Interactions::Except(names)) => (vec![], names.iter().map(String::as_str).collect()),
        None => (vec![], vec![]),
    };
    let ids: Vec<&str> = filter
        .ids
        .as_deref()
        .map_or(vec![], |ids| ids.split(',').collect());
    let page = client
        .list_content(&ContentQuery {
            ids: &ids,
            kind: filter.kind.map(ContentKind::of_kernel),
            title: filter.title.as_deref(),
            interactions: &among,
            interactions_except: &except,
            topic: filter.topic.as_deref(),
            order: ContentOrder::NewestFirst,
            limit: Some(page.limit()),
            cursor: cursor.as_ref(),
            ..ContentQuery::default()
        })
        .await
        .map_err(|error| kernel::failure(&error))?;
    let sections = page.data.iter();
    let sections: Vec<(String, u32)> = sections
        .filter(|content| ContentKind::from_kernel(content.kind) == Some(ContentKind::Section))
        .map(|content| (content.id.to_string(), content.version))
        .collect();
    let mut points = HashMap::new();
    if !sections.is_empty() {
        let mut transaction = organization_transaction(state.pool(), organization).await?;
        points = question_sets::points_of(&mut transaction, &sections).await?;
        transaction.commit().await?;
    }
    Ok(Json(Page {
        data: page
            .data
            .into_iter()
            .filter(|content| !previews::is_name(&content.qti_identifier))
            .filter_map(|content| {
                let kind = ContentKind::from_kernel(content.kind)?;
                Some(ListedContent {
                    question_kinds: (kind == ContentKind::Item)
                        .then(|| QuestionKind::of_content(&content.interactions)),
                    points: content
                        .maximum_score
                        .or_else(|| points.remove(content.id.as_str())),
                    content: Content {
                        id: content.id.to_string(),
                        kind,
                        qti_identifier: content.qti_identifier,
                        title: content.title,
                        version: content.version,
                        topic: content.topic,
                        created_at: content.created_at,
                    },
                })
            })
            .collect(),
        next_cursor: page.next_cursor.map(|cursor| cursor.as_str().to_owned()),
    }))
}

#[utoipa::path(
    get,
    path = "/content/{content}",
    operation_id = "get_content",
    tag = "content",
    summary = "Retrieve a content object",
    description = "A content object of the item bank, as of its latest version.",
    params(
        ("content" = String, Path, description = "The content object's identifier in the kernel, with the prefix of its kind"),
    ),
    responses(
        (status = 200, description = "The content object", body = Content, headers(
            ("ETag" = String, description = "The entity tag of what a change of the content object changes"),
        )),
        KernelProblems,
    ),
    security(("staff_session" = ["content:read"]), ("platform_credential" = ["content:read"])),
)]
pub(crate) async fn get(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    content: Result<Path<String>, PathRejection>,
) -> Result<Tagged<Content>, ApiError> {
    let (kind, content) = content_object(content?.0)?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let client = kernel::authorized(&state, organization, actor, Scope::ContentRead).await?;
    let read = client
        .get_content(&content)
        .await
        .map_err(|error| missing(&error, &content))?;
    Ok(Tagged::of::<UpdateContent>(Content::new(kind, read)))
}

#[utoipa::path(
    get,
    path = "/content/{content}/versions/{version}",
    operation_id = "get_content_version",
    tag = "content",
    summary = "Read a content version",
    description = "The document of a version of a content object of the item bank, byte for byte as it was \
                   imported. The audit trail holds who read that of an item or a stimulus, as `content.read`.",
    params(
        ("content" = String, Path, description = "The content object's identifier in the kernel, with the prefix of its kind"),
        ("version" = u32, Path, minimum = 1, description = "The number of the version"),
    ),
    responses(
        (status = 200, description = "The version's QTI document", body = String, content_type = "application/xml"),
        (status = 404, description = "No content object of the item bank has the identifier, or it has no such version: `not_found`"),
        KernelProblems,
    ),
    security(("staff_session" = ["content:read"]), ("platform_credential" = ["content:read"])),
)]
pub(crate) async fn get_version(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    path: Result<Path<(String, String)>, PathRejection>,
) -> Result<([(HeaderName, &'static str); 1], Body), ApiError> {
    let (kind, content, version) = content_version(path?.0)?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let client = kernel::authorized(&state, organization, actor, Scope::ContentRead).await?;
    let document = client
        .get_content_version(&content, version)
        .await
        .map_err(|error| read_failure(&error, &content, version))?;
    // A test and a section name their items, and hold none.
    if matches!(kind, ContentKind::Item | ContentKind::Stimulus) {
        let version = (&content, version);
        readings::record(&state, &authenticated, Scope::ContentRead, version).await?;
    }
    Ok(([(CONTENT_TYPE, XML)], Body::new(document.body)))
}

provatia_api::named_values! {
    /// Who, other than response processing, gives an outcome its value.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum ExternalScored(
        "who scores an outcome externally",
        "Who, other than response processing, gives an outcome its value, as its declaration's \
         `external-scored` states: `human` or `external_machine`."
    ) {
        /// A person, such as a marker.
        Human = "human",
        /// A program other than the kernel.
        ExternalMachine = "external_machine",
    }
}

/// An outcome variable a content version declares.
#[derive(Debug, Serialize, ToSchema)]
struct DescribedOutcome {
    /// The `identifier` of its `qti-outcome-declaration`.
    identifier: String,
    /// The least value it normally takes, its `normal-minimum`, when
    /// declared.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    minimum: Option<f64>,
    /// The greatest value it normally takes, its `normal-maximum`, when
    /// declared.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    maximum: Option<f64>,
    /// Who scores it, when it is scored externally.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    external_scored: Option<ExternalScored>,
}

/// An element of a content version's document whose behaviour QTI leaves
/// to a vendor.
#[derive(Debug, Serialize, ToSchema)]
struct VendorExtension {
    /// The element's name: `qti-custom-interaction`, `qti-custom-operator`,
    /// `qti-selection`, or `qti-ordering`.
    kind: String,
    /// The line it is at, counted from 1.
    line: u32,
    /// The column it is at, counted from 1 in characters.
    column: u32,
}

/// A processing rule of a content version's document that sets a variable
/// to a value the variable cannot hold, which leaves it without one.
#[derive(Debug, Serialize, ToSchema)]
struct MisfitRule {
    /// The variable the rule sets.
    #[schema(value_type = String)]
    variable: QtiIdentifier,
    /// The QTI `cardinality` and `base-type` tokens the variable declares,
    /// such as `single float`.
    declared: String,
    /// Those of the value the rule gives, such as `single integer`, each
    /// where the document tells it.
    given: String,
    /// The line the rule is at, counted from 1.
    line: u32,
    /// The column it is at, counted from 1 in characters.
    column: u32,
}

/// What a content version declares and uses, read without executing it.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ContentDescription {
    /// The title the version declares.
    title: String,
    /// Its outcome variables, in the order declared.
    outcomes: Vec<DescribedOutcome>,
    /// The kinds of question it asks, in order of first use: for a test,
    /// those of the items its version pins, and for a section document,
    /// those of the items its references name.
    question_kinds: Vec<QuestionKind>,
    /// Whether it declares a context variable, `QTI_CONTEXT` included, whose
    /// value a preview or an examination gives; those of the same items
    /// count.
    declares_context: bool,
    /// Each element of its document whose behaviour QTI leaves to a vendor.
    vendor_extensions: Vec<VendorExtension>,
    /// Each processing rule of its document that never gives its variable a
    /// value.
    misfit_rules: Vec<MisfitRule>,
    /// What is wrong with the key of an item; absent where nothing is.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    key_fault: Option<KeyFault>,
    /// Each response variable of an item whose key no candidate can give, in
    /// document order.
    unmatched_keys: Vec<UnmatchedKey>,
    /// Each companion material an item declares, by kind.
    companion_materials: Vec<CompanionMaterial>,
    /// The test parts and sections of a test, with their time limits;
    /// absent for another kind of content.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    structure: Option<TestStructure>,
}

/// The test parts and sections of a test, in order.
#[derive(Debug, Serialize, ToSchema)]
struct TestStructure {
    /// The test's own time limits.
    time_limits: TimeLimits,
    /// Its test parts.
    parts: Vec<PartStructure>,
}

/// The time limits of a test, a test part, or a section, in seconds.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct TimeLimits {
    /// The least time a candidate spends, its `min-time`, when declared.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    minimum_seconds: Option<f64>,
    /// Its time limit, its `max-time`, when declared.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    maximum_seconds: Option<f64>,
}

impl From<provatia_kernel_client::TimeLimits> for TimeLimits {
    fn from(limits: provatia_kernel_client::TimeLimits) -> Self {
        Self {
            minimum_seconds: limits.minimum_seconds,
            maximum_seconds: limits.maximum_seconds,
        }
    }
}

provatia_api::named_values! {
    /// When the responses of a test part are processed.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum SubmissionMode(
        "a submission mode",
        "When the responses of a test part are processed: `individual`, those of each item when it is \
         submitted, or `simultaneous`, those of every item when the part ends."
    ) {
        /// Those of each item, when the item is submitted.
        Individual = "individual",
        /// Those of every item, when the part ends.
        Simultaneous = "simultaneous",
    }
}

/// A test part, with its sections.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct PartStructure {
    /// The `identifier` of its `qti-test-part`.
    identifier: String,
    /// Its `title`, when it has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    title: Option<String>,
    /// How a candidate moves through its items.
    navigation_mode: NavigationMode,
    /// When its responses are processed.
    submission_mode: SubmissionMode,
    /// Its own time limits.
    time_limits: TimeLimits,
    /// Its sections in document order, each section a section holds after
    /// it.
    sections: Vec<SectionStructure>,
}

/// A section of a test part.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct SectionStructure {
    /// How many sections hold it: 0 for one its test part holds, and one
    /// more than the nearest section before it of one less for one that
    /// section holds.
    #[schema(minimum = 0)]
    depth: u32,
    /// The `identifier` of its `qti-assessment-section`.
    identifier: String,
    /// Its title.
    title: String,
    /// Its own time limits.
    time_limits: TimeLimits,
    /// The item references it holds itself.
    #[schema(minimum = 0)]
    item_references: u32,
    /// How many of its members its selection presents, when it selects.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    presented: Option<i32>,
}

impl TestStructure {
    /// The structure the kernel gives as `structure`, or `None` for a mode
    /// a later kernel added.
    fn of_kernel(structure: provatia_kernel_client::TestStructure) -> Option<Self> {
        let parts = structure
            .parts
            .into_iter()
            .map(|part| {
                Some(PartStructure {
                    identifier: part.identifier.to_string(),
                    title: part.title,
                    navigation_mode: match part.navigation_mode {
                        provatia_kernel_client::NavigationMode::Linear => NavigationMode::Linear,
                        provatia_kernel_client::NavigationMode::Nonlinear => {
                            NavigationMode::Nonlinear
                        }
                        _ => return None,
                    },
                    submission_mode: match part.submission_mode {
                        provatia_kernel_client::SubmissionMode::Individual => {
                            SubmissionMode::Individual
                        }
                        provatia_kernel_client::SubmissionMode::Simultaneous => {
                            SubmissionMode::Simultaneous
                        }
                        _ => return None,
                    },
                    time_limits: part.time_limits.into(),
                    sections: part
                        .sections
                        .into_iter()
                        .map(|section| SectionStructure {
                            depth: section.depth,
                            identifier: section.identifier.to_string(),
                            title: section.title,
                            time_limits: section.time_limits.into(),
                            item_references: u32::try_from(section.item_references.len())
                                .unwrap_or(u32::MAX),
                            presented: section.presented,
                        })
                        .collect(),
                })
            })
            .collect::<Option<_>>()?;
        Some(Self {
            time_limits: structure.time_limits.into(),
            parts,
        })
    }
}

impl ContentDescription {
    /// The description of `described`, as the kernel gives it, or `None`
    /// when it scores an outcome externally, or gives a test part a mode,
    /// in a way a later kernel added.
    fn of_kernel(described: provatia_kernel_client::ContentDescription) -> Option<Self> {
        let outcomes = described
            .outcomes
            .into_iter()
            .map(|outcome| {
                let external_scored = match outcome.external_scored {
                    None => None,
                    Some(provatia_kernel_client::ExternalScored::Human) => {
                        Some(ExternalScored::Human)
                    }
                    Some(provatia_kernel_client::ExternalScored::ExternalMachine) => {
                        Some(ExternalScored::ExternalMachine)
                    }
                    Some(_) => return None,
                };
                Some(DescribedOutcome {
                    identifier: outcome.identifier.to_string(),
                    minimum: outcome.minimum,
                    maximum: outcome.maximum,
                    external_scored,
                })
            })
            .collect::<Option<_>>()?;
        let structure = described
            .structure
            .map(TestStructure::of_kernel)
            .map_or(Some(None), |structure| structure.map(Some))?;
        Some(Self {
            structure,
            title: described.title,
            outcomes,
            question_kinds: QuestionKind::of_content(&described.interactions),
            declares_context: !described.context_variables.is_empty(),
            vendor_extensions: described
                .vendor_extensions
                .into_iter()
                .map(|extension| VendorExtension {
                    kind: extension.kind,
                    line: extension.line,
                    column: extension.column,
                })
                .collect(),
            misfit_rules: described
                .misfit_rules
                .into_iter()
                .map(|rule| MisfitRule {
                    variable: rule.variable,
                    declared: rule.declared,
                    given: rule.given,
                    line: rule.line,
                    column: rule.column,
                })
                .collect(),
            key_fault: described.key_fault.map(KeyFault::from),
            unmatched_keys: described
                .unmatched_keys
                .into_iter()
                .map(UnmatchedKey::from)
                .collect(),
            companion_materials: described
                .companion_materials
                .into_iter()
                .map(CompanionMaterial::from)
                .collect(),
        })
    }
}

#[utoipa::path(
    get,
    path = "/content/{content}/versions/{version}/description",
    operation_id = "describe_content_version",
    tag = "content",
    summary = "Describe a content version",
    description = "What a version of a content object of the item bank declares and uses, read without \
                   executing it: its title, its outcomes with their ranges and who scores them externally, \
                   the kinds of question it asks, its vendor-defined extensions, what will not work in an \
                   item, and, for a test, its test parts and sections with their time limits.",
    params(
        ("content" = String, Path, description = "The content object's identifier in the kernel, with the prefix of its kind"),
        ("version" = u32, Path, minimum = 1, description = "The number of the version"),
    ),
    responses(
        (status = 200, description = "The version's description", body = ContentDescription),
        (status = 404, description = "No content object of the item bank has the identifier, or it has no such version: `not_found`"),
        KernelProblems,
    ),
    security(("staff_session" = ["content:read"]), ("platform_credential" = ["content:read"])),
)]
pub(crate) async fn describe_version(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    path: Result<Path<(String, String)>, PathRejection>,
) -> Result<Json<ContentDescription>, ApiError> {
    let (_, content, version) = content_version(path?.0)?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let client = kernel::authorized(&state, organization, actor, Scope::ContentRead).await?;
    let described = client
        .describe_content_version(&content, version)
        .await
        .map_err(|error| read_failure(&error, &content, version))?;
    let description = ContentDescription::of_kernel(described).ok_or_else(|| {
        ApiError::internal(
            "the kernel described an outcome scored externally, or a test part's mode, by a \
             value the assessment platform does not know",
            [
                ("content", json!(content.as_str())),
                ("version", json!(version)),
            ],
        )
    })?;
    Ok(Json(description))
}

/// The kind, the identifier, and the version number of a content version,
/// as a path names them: a content object as [`content_object`] reads it,
/// and a whole number from 1, or a refusal as naming no resource.
fn content_version(
    (content, version): (String, String),
) -> Result<(ContentKind, ResourceId, u32), ApiError> {
    let (kind, content) = content_object(content)?;
    let version = version
        .parse::<u32>()
        .ok()
        .filter(|version| *version >= 1)
        .ok_or_else(|| ApiError::not_found(format!("{version} names no version")))?;
    Ok((kind, content, version))
}

/// The kind and the identifier of a content object, as a path names it:
/// an identifier whose prefix names a kind, or a refusal as naming no
/// resource.
pub(crate) fn content_object(content: String) -> Result<(ContentKind, ResourceId), ApiError> {
    let content = ResourceId::from(content);
    let kind = ContentKind::of(&content)
        .ok_or_else(|| ApiError::not_found(format!("{content} names no content object")))?;
    Ok((kind, content))
}

/// The latest version of each of `contents`, content objects of `kind`, once,
/// in their order, asked of the kernel with `client`.
pub(crate) async fn latest_of(
    client: &Client,
    kind: ContentKind,
    contents: impl IntoIterator<Item = String>,
) -> Result<Vec<Content>, ApiError> {
    let mut named = HashSet::new();
    let contents: Vec<ResourceId> = contents
        .into_iter()
        .filter(|content| named.insert(content.clone()))
        .map(ResourceId::from)
        .collect();
    stream::iter(contents)
        .map(async |content| {
            let held = client.get_content(&content).await?;
            Ok::<_, provatia_kernel_client::RequestError>(Content::new(kind, held))
        })
        .buffered(REQUESTS_AT_ONCE)
        .try_collect()
        .await
        .map_err(|error| kernel::failure(&error))
}

/// The answer to a read of `content` the kernel did not serve: one it found
/// nothing at names no content object of the item bank.
pub(crate) fn missing(
    error: &provatia_kernel_client::RequestError,
    content: &ResourceId,
) -> ApiError {
    match error.problem() {
        Some(problem) if problem.code == ProblemCode::NotFound => {
            ApiError::not_found(format!("{content} names no content object"))
        }
        _ => kernel::failure(error),
    }
}

/// The answer to a read of version `version` of `content` the kernel did
/// not serve: one it found nothing at names no resource of the item bank.
pub(crate) fn read_failure(
    error: &provatia_kernel_client::RequestError,
    content: &ResourceId,
    version: u32,
) -> ApiError {
    match error.problem() {
        Some(problem) if problem.code == ProblemCode::NotFound => {
            ApiError::not_found(format!("{content} has no version {version}"))
        }
        _ => kernel::failure(error),
    }
}

/// The number of a version, a whole number from 1.
pub(crate) fn version(value: &Value) -> Result<u32, String> {
    value
        .as_u64()
        .and_then(|version| u32::try_from(version).ok())
        .filter(|version| *version >= 1)
        .ok_or_else(|| "must be a whole number from 1".to_owned())
}
