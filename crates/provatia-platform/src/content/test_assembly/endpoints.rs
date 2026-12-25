//! The endpoints of tests: listed and read with their outlines, also by
//! someone who creates examinations and reads no content, assembled from
//! items of the item bank, returned with what they were assembled from, and
//! revised (`specs/platform/test-assembly`).

use std::collections::HashSet;

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use provatia_api::{Members, Page, PageQuery, member};
use provatia_kernel_client::{Client, Cursor, ProblemCode, ResourceId, TestQuery};
use provatia_qti::Identifier;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use utoipa::ToSchema;

use super::qti_document::{PASS, SCORE};
use super::storing::{Target, assemble};
use super::{
    AssembledVersion, Assembly, AssemblyItem, AssemblyPart, AssemblySection, ExplanationsShown,
    NavigationMode, PartSection, Rules, ScoreScale, ScoresShown, SetInTest, ShownEach,
};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::authorize;
use crate::api::idempotency::IdempotencyKey;
use crate::api::path_id::PathId;
use crate::api::problem::{
    ApiError, Code, ContentReadProblems, ContentWriteChangeProblems, KernelProblems, Problem,
    TestsReadProblems,
};
use crate::api::{Created, created, filter_text, kernel};
use crate::content::endpoints::{Content, latest_of, version};
use crate::content::outlines::{self, Outline, TestVersion};
use crate::content::questions::documents::texts::Text;
use crate::content::questions::endpoints::VersionQuery;
use crate::content::test_storing::{MAX_ITEMS, MAX_SECTIONS};
use crate::content::test_templates::{TemplateId, made_tests};
use crate::content::{ContentKind, previews};
use crate::database::organization_transaction;
use crate::decimals::of_hundredths;
use crate::id::{ItemId, OrganizationId, SectionId, TestId};
use crate::state::ApiState;
use crate::text::bounded;

/// The characters the title of a test, a test part, or a section holds at
/// most.
const MAX_TITLE_CHARACTERS: usize = 200;

/// The characters of the label by which candidates read a score at most.
const MAX_LABEL_CHARACTERS: usize = 100;

/// The test parts of an assembly at most.
const MAX_PARTS: usize = 50;

/// The seconds of a time limit at most, a day.
const MAX_TIME_LIMIT_SECONDS: i32 = 86_400;

/// The tries at an item at most, where they have a limit.
const MAX_TRIES: i32 = 100;

/// A test of the item bank, as an examination offers it, with the outline of
/// a version: the latest, unless the request names another.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct Test {
    /// Its identifier in the kernel.
    #[schema(value_type = TestId)]
    pub(in crate::content) id: String,
    /// The title of its latest version.
    title: String,
    /// The number of its latest version, its versions being numbered from 1.
    #[schema(minimum = 1)]
    version: u32,
    /// The identifier of the template it was made from, which a later release
    /// may no longer have; absent for a test made otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    template: Option<TemplateId>,
    /// What the version declares and holds.
    #[serde(flatten)]
    outline: Outline,
}

/// The filters of the list of tests.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct TestFilter {
    /// Only tests whose latest version's title contains this text, compared
    /// without regard to case.
    #[param(nullable = false)]
    title: Option<String>,
}

#[utoipa::path(
    get,
    path = "/tests",
    operation_id = "list_tests",
    tag = "content",
    summary = "List the tests an examination may offer",
    description = "The tests of the item bank by identifier, title, and version, oldest first, a page at a time, also \
                   for who creates examinations and need not read content, each with the outcome variables its \
                   latest version declares at test level, its test parts and sections, and whether it declares \
                   context variables.",
    params(TestFilter, PageQuery),
    responses(
        (status = 200, description = "A page of the tests", body = Page<Test>),
        (status = 400, description = "The query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        TestsReadProblems,
        (status = 422, description = "The title holds a control character, or the limit or the cursor is invalid: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        KernelProblems,
    ),
    security(
        ("staff_session" = ["examinations:write"]), ("platform_credential" = ["examinations:write"]),
        ("staff_session" = ["content:read"]), ("platform_credential" = ["content:read"]),
    ),
)]
pub(crate) async fn list(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    filter: Result<Query<TestFilter>, QueryRejection>,
    page: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Page<Test>>, ApiError> {
    let Query(filter) = filter?;
    let checked = filter_text("title", filter.title.as_deref());
    let (page, ()) = page?
        .0
        .validate_with(checked.map_err(|invalid| vec![invalid]))?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let client = kernel::authorized_either(&state, organization, actor, TESTS_READ).await?;
    let cursor = page.cursor().map(Cursor::from);
    let failed = |error| kernel::failure(&error);
    let page = client
        .list_tests(&TestQuery {
            title: filter.title.as_deref(),
            limit: Some(page.limit()),
            cursor: cursor.as_ref(),
        })
        .await
        .map_err(failed)?;
    let listed = page
        .data
        .into_iter()
        .filter(|test| !previews::is_name(&test.qti_identifier))
        .map(|test| Listed {
            id: test.id,
            title: test.title,
            version: test.version,
            outlined: test.version,
        })
        .collect();
    Ok(Json(Page {
        data: outlined(&state, &client, organization, listed).await?,
        next_cursor: page.next_cursor.map(|cursor| cursor.as_str().to_owned()),
    }))
}

#[utoipa::path(
    get,
    path = "/tests/{test}",
    operation_id = "get_test",
    tag = "content",
    summary = "Retrieve a test",
    description = "The test as the list of tests shows it, also for who creates examinations and need not read \
                   content, with the outline of the version the query names.",
    params(("test" = TestId, Path, description = "The test's identifier in the kernel"), VersionQuery),
    responses(
        (status = 200, description = "The test, with its latest version's title and number, and the outline of the version named", body = Test),
        (status = 400, description = "The path or the query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        TestsReadProblems,
        (status = 404, description = "No test of the item bank has the identifier, or it has no such version: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The version is no whole number from 1: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        KernelProblems,
    ),
    security(
        ("staff_session" = ["examinations:write"]), ("platform_credential" = ["examinations:write"]),
        ("staff_session" = ["content:read"]), ("platform_credential" = ["content:read"]),
    ),
)]
pub(crate) async fn get(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(test): PathId<TestId>,
    version: Result<Query<VersionQuery>, QueryRejection>,
) -> Result<Json<Test>, ApiError> {
    let version = version?.0.check()?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let client = kernel::authorized_either(&state, organization, actor, TESTS_READ).await?;
    Ok(Json(
        read(&state, &client, organization, test, version).await?,
    ))
}

/// The scopes either of which reads the tests: an examination is created
/// with `examinations:write` alone (`specs/platform/access` "Tests named
/// without their content"), and a test is assembled by who reads content.
const TESTS_READ: [Scope; 2] = [Scope::ExaminationsWrite, Scope::ContentRead];

/// The test `test` of `organization`, read with `client`, with the outline of
/// `version`, or of its latest; 404 for one the item bank does not hold, the
/// test of a preview, or a version the test has not.
pub(in crate::content) async fn read(
    state: &ApiState,
    client: &Client,
    organization: OrganizationId,
    test: TestId,
    version: Option<u32>,
) -> Result<Test, ApiError> {
    let not_found = || ApiError::not_found(format!("no test is {test}"));
    let held = client
        .get_content(
            provatia_kernel_client::ContentKind::Test,
            &ResourceId::from(test.to_string()),
        )
        .await
        .map_err(|error| match error.problem() {
            Some(problem) if problem.code == ProblemCode::NotFound => not_found(),
            _ => kernel::failure(&error),
        })?;
    if previews::is_name(&held.qti_identifier) {
        return Err(not_found());
    }
    let outline_of = version.unwrap_or(held.version);
    if outline_of > held.version {
        return Err(ApiError::not_found(format!(
            "{test} has no version {outline_of}"
        )));
    }
    let listed = vec![Listed {
        id: provatia_kernel_client::TestId::from(test.to_string()),
        title: held.title,
        version: held.version,
        outlined: outline_of,
    }];
    outlined(state, client, organization, listed)
        .await?
        .pop()
        .ok_or_else(not_found)
}

/// A test as the kernel lists it.
struct Listed {
    id: provatia_kernel_client::TestId,
    title: String,
    version: u32,
    /// The version whose outline is given.
    outlined: u32,
}

/// Each of `tests` with its template, if it was made from one, and with the
/// outline it is to have: kept by the assessment platform, or read with
/// `client` and kept.
async fn outlined(
    state: &ApiState,
    client: &Client,
    organization: OrganizationId,
    tests: Vec<Listed>,
) -> Result<Vec<Test>, ApiError> {
    let failed = |error| kernel::failure(&error);
    let versions: Vec<TestVersion> = tests
        .iter()
        .map(|test| (test.id.clone(), test.outlined))
        .collect();
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let mut kept = outlines::list(&mut transaction, &versions).await?;
    let mut templates = made_tests::templates(&mut transaction, &versions).await?;
    transaction.commit().await?;
    let missing: Vec<TestVersion> = versions
        .into_iter()
        .filter(|version| !kept.contains_key(version))
        .collect();
    if !missing.is_empty() {
        let read = outlines::read(client, &missing).await.map_err(failed)?;
        let mut transaction = organization_transaction(state.pool(), organization).await?;
        outlines::insert(&mut transaction, organization, &read).await?;
        transaction.commit().await?;
        kept.extend(read);
    }
    Ok(tests
        .into_iter()
        .filter_map(|test| {
            let outline = kept.remove(&(test.id.clone(), test.outlined))?;
            Some(Test {
                template: templates.remove(test.id.as_str()),
                id: test.id.to_string(),
                title: test.title,
                version: test.version,
                outline,
            })
        })
        .collect())
}

/// A request to assemble a test.
#[derive(Debug, ToSchema)]
pub(crate) struct AssembleTest {
    /// The test's QTI identifier; one the assessment platform generates
    /// when absent.
    #[schema(value_type = Option<String>, nullable = false)]
    qti_identifier: Option<Identifier>,
    /// What the test is assembled from.
    #[serde(flatten)]
    assembly: Assembly,
}

impl AssembleTest {
    /// The request `members` hold.
    fn read(mut members: Members<ApiError>) -> Result<Self, ApiError> {
        let qti_identifier = members.optional("qti_identifier", member::parsed::<Identifier>);
        let assembly = assembly(&mut members);
        members.finish(assembly.map(|assembly| Self {
            qti_identifier,
            assembly,
        }))
    }
}

/// A version of an assembled test.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct AssembledTest {
    /// The test's identifier in the kernel.
    id: TestId,
    /// Its QTI identifier.
    qti_identifier: String,
    /// The number of the version.
    #[schema(minimum = 1)]
    version: i32,
    /// What the version was assembled from.
    assembly: Assembly,
}

impl From<(TestId, AssembledVersion)> for AssembledTest {
    fn from((id, assembled): (TestId, AssembledVersion)) -> Self {
        Self {
            id,
            qti_identifier: assembled.qti_identifier,
            version: assembled.version,
            assembly: assembled.assembly,
        }
    }
}

#[utoipa::path(
    post,
    path = "/tests",
    operation_id = "assemble_test",
    tag = "content",
    summary = "Assemble a test",
    description = "Creates a test of the item bank from test parts of sections of its items, in order, stored in the \
                   kernel as a QTI 3.0.1 test, whose first version refers to the version of each item and each \
                   question set the request names or, where it names none, to the latest at that moment. The test declares \
                   `SCORE`, and an outcome named by each test part and section, as the sum of the `SCORE`s of the \
                   items presented in it; `score_scale` may make `SCORE` a score out of 100.",
    params(IdempotencyKey),
    request_body(content = AssembleTest, content_type = "application/json"),
    responses(
        (status = 201, description = "The test, at version 1, or the one the first request with the idempotency key assembled, as of its latest version; `GET /v1/tests/{test}/assembly` reads what it was assembled from", body = Test, headers(("Location" = String, description = "The path of the test"))),
        (status = 400, description = "The body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ContentWriteChangeProblems,
        (status = 404, description = "The test an earlier request with the idempotency key assembled was deleted since: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Another test of the item bank has the QTI identifier: `qti_identifier_in_use`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than 2 MiB: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not `application/json`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The body is invalid, or names an item or a version the item bank lacks: `invalid_request`; the kernel refused the test: `invalid_content`; or the `Idempotency-Key` header names another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        KernelProblems,
    ),
    security(("staff_session" = ["content:write"]), ("platform_credential" = ["content:write"])),
)]
pub(crate) async fn create(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    members: Members<ApiError>,
) -> Result<Created<Test>, ApiError> {
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let client = kernel::authorized(&state, organization, actor, Scope::ContentWrite).await?;
    let once = key.of(members.fingerprint("assemble test", &[]));
    let AssembleTest {
        qti_identifier,
        assembly,
    } = AssembleTest::read(members)?;
    let target = Target::New(qti_identifier);
    let asked = (&state, &client);
    let (test, _) = assemble(asked, &authenticated, &once, target, assembly).await?;
    let test = read(&state, &client, organization, test, None).await?;
    Ok(created(format!("/v1/tests/{}", test.id), test))
}

#[utoipa::path(
    get,
    path = "/tests/{test}/assembly",
    operation_id = "get_assembly",
    tag = "content",
    summary = "Retrieve the assembly of a test",
    description = "What the latest version the assessment platform assembled of a test was assembled from, in the form \
                   a revision takes.",
    params(("test" = TestId, Path, description = "The test's identifier in the kernel")),
    responses(
        (status = 200, description = "The test, as of its latest assembled version", body = AssembledTest),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ContentReadProblems,
        (status = 404, description = "No test of the item bank has the identifier: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The test was imported or made from a template, not assembled: `test_not_assembled`", body = Problem, content_type = "application/problem+json"),
        KernelProblems,
    ),
    security(("staff_session" = ["content:read"]), ("platform_credential" = ["content:read"])),
)]
pub(crate) async fn get_assembly(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(test): PathId<TestId>,
) -> Result<Json<AssembledTest>, ApiError> {
    let organization = authenticated.organization();
    authorize(
        state.pool(),
        organization,
        authenticated.actor(),
        Scope::ContentRead,
    )
    .await?;
    let assembled = latest(&state, organization, test).await?;
    Ok(Json((test, assembled).into()))
}

/// What an assembly names, as the item bank lists it.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ItemsOfAssembly {
    /// Each item the assembly names, once, in its order, as of its latest
    /// version.
    items: Vec<Content>,
    /// Each question set it names, likewise.
    question_sets: Vec<Content>,
}

#[utoipa::path(
    get,
    path = "/tests/{test}/assembly/items",
    operation_id = "list_assembly_items",
    tag = "content",
    summary = "List the items and the question sets of an assembled test",
    description = "Each item and each question set that the latest assembly of a test names, with its title, its \
                   QTI identifier, and the number of its latest version, whichever version the assembly takes: at \
                   most the 1,000 an assembly holds.",
    params(("test" = TestId, Path, description = "The test's identifier in the kernel")),
    responses(
        (status = 200, description = "The items and the question sets", body = ItemsOfAssembly),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ContentReadProblems,
        (status = 404, description = "No test of the item bank has the identifier: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The test was imported or made from a template, so it has no assembly: `test_not_assembled`", body = Problem, content_type = "application/problem+json"),
        KernelProblems,
    ),
    security(("staff_session" = ["content:read"]), ("platform_credential" = ["content:read"])),
)]
pub(crate) async fn list_assembly_items(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(test): PathId<TestId>,
) -> Result<Json<ItemsOfAssembly>, ApiError> {
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let client = kernel::authorized(&state, organization, actor, Scope::ContentRead).await?;
    let assembled = latest(&state, organization, test).await?;
    let items = assembled.assembly.items();
    let items = items.map(|item| item.item.to_string());
    let items = latest_of(&client, ContentKind::Item, items).await?;
    let sets = assembled.assembly.question_sets();
    let sets = sets.map(|set| set.question_set.to_string());
    let question_sets = latest_of(&client, ContentKind::Section, sets).await?;
    Ok(Json(ItemsOfAssembly {
        items,
        question_sets,
    }))
}

#[utoipa::path(
    post,
    path = "/tests/{test}/versions",
    operation_id = "revise_test",
    tag = "content",
    summary = "Revise an assembled test",
    description = "Creates the next version of a test the assessment platform assembled from a revised assembly, \
                   whole; its earlier versions stay as they were. An item named without a version is taken in its \
                   latest version at that moment.",
    params(
        ("test" = TestId, Path, description = "The test's identifier in the kernel"),
        IdempotencyKey,
    ),
    request_body(content = Assembly, content_type = "application/json"),
    responses(
        (status = 201, description = "The test, as of its latest version, the one created by this request or the first with the idempotency key unless another was created since", body = Test, headers(("Location" = String, description = "The path of the version created"))),
        (status = 400, description = "The path cannot be decoded, or the body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ContentWriteChangeProblems,
        (status = 404, description = "No test of the item bank has the identifier: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The test was imported or made from a template, not assembled: `test_not_assembled`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than 2 MiB: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not `application/json`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The body is invalid, or names an item or a version the item bank lacks: `invalid_request`; the kernel refused the test: `invalid_content`; or the `Idempotency-Key` header names another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        KernelProblems,
    ),
    security(("staff_session" = ["content:write"]), ("platform_credential" = ["content:write"])),
)]
pub(crate) async fn revise(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    named: Result<PathId<TestId>, ApiError>,
    key: IdempotencyKey,
    mut members: Members<ApiError>,
) -> Result<Created<Test>, ApiError> {
    let PathId(test) = named?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let client = kernel::authorized(&state, organization, actor, Scope::ContentWrite).await?;
    let once = key.of(members.fingerprint("revise test", &[test.uuid().as_bytes()]));
    let revised = assembly(&mut members);
    let assembly = members.finish(revised)?;
    let held = latest(&state, organization, test).await?;
    let qti_identifier = held.qti_identifier.parse().map_err(|_| {
        ApiError::internal(
            "a stored QTI identifier is not one",
            [("test", json!(test.to_string()))],
        )
    })?;
    let target = Target::NextVersion(test, qti_identifier);
    let asked = (&state, &client);
    let (test, version) = assemble(asked, &authenticated, &once, target, assembly).await?;
    let location = format!("/v1/content/{test}/versions/{version}");
    Ok(created(
        location,
        read(&state, &client, organization, test, None).await?,
    ))
}

/// The latest version assembled of `test`, of `organization`.
///
/// # Errors
///
/// Answers 409 for a test of the item bank that was not assembled, and 404
/// for one the item bank does not hold.
async fn latest(
    state: &ApiState,
    organization: OrganizationId,
    test: TestId,
) -> Result<AssembledVersion, ApiError> {
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    if let Some(assembled) = super::load(&mut transaction, test, None).await? {
        transaction.commit().await?;
        return Ok(assembled);
    }
    let client = kernel::client_in(state, &mut transaction, organization).await?;
    transaction.commit().await?;
    let held = client
        .get_test(&provatia_kernel_client::TestId::from(test.to_string()))
        .await;
    Err(match held {
        Ok(_) => ApiError::new(
            Code::TestNotAssembled,
            format!("the test {test} was imported or made from a template, so it has no assembly"),
        ),
        Err(error) => match error.problem() {
            Some(problem) if problem.code == ProblemCode::NotFound => {
                ApiError::not_found(format!("no test is {test}"))
            }
            _ => kernel::failure(&error),
        },
    })
}

/// The assembly `members` hold.
fn assembly(members: &mut Members<ApiError>) -> Option<Assembly> {
    let title = members.required("title", title);
    let navigation_mode = members.required("navigation_mode", member::enumerated::<NavigationMode>);
    let explanations_shown = members
        .optional(
            "explanations_shown",
            member::enumerated::<ExplanationsShown>,
        )
        .unwrap_or_default();
    let time_limit_seconds = members.optional("time_limit_seconds", time_limit);
    let least_time_seconds = members.optional("least_time_seconds", |value| {
        member::integer_within(
            value,
            1..=time_limit_seconds.unwrap_or(MAX_TIME_LIMIT_SECONDS),
        )
    });
    let instructions = members.optional("instructions", instructions);
    let scores_shown = members.optional_object("scores_shown", scores_shown);
    let mut labels_pass = false;
    let pass_label = members.optional("pass_label", |value| {
        labels_pass = true;
        candidate_label(value)
    });
    let score_scale = members
        .optional("score_scale", member::enumerated::<ScoreScale>)
        .unwrap_or_default();
    let mut states_pass_score = false;
    let pass_score = members.optional("pass_score", |value| {
        states_pass_score = true;
        of_hundredths(value)
    });
    let mut named = Named::default();
    let parts = members.required_each("parts", 1..=MAX_PARTS, |entry| {
        part(entry, &mut named, explanations_shown)
    });
    let sections = parts
        .iter()
        .flatten()
        .map(|part| part.sections.len())
        .sum::<usize>();
    if sections > MAX_SECTIONS {
        members.fault(
            "parts",
            &format!("must hold at most {MAX_SECTIONS} sections in all, and holds {sections}"),
        );
    }
    let items = parts
        .iter()
        .flatten()
        .flat_map(|part| &part.sections)
        .map(|section| section.items().len())
        .sum::<usize>();
    if items > MAX_ITEMS {
        members.fault(
            "parts",
            &format!("must name at most {MAX_ITEMS} items in all, and names {items}"),
        );
    }
    let assembly = Assembly {
        title: title?,
        navigation_mode: navigation_mode?,
        explanations_shown,
        time_limit_seconds,
        least_time_seconds,
        instructions,
        score_scale,
        pass_score,
        pass_label,
        scores_shown,
        parts: parts?,
    };
    match (assembly.has_pass_mark() || states_pass_score, labels_pass) {
        (true, false) => members.fault("pass_label", "is required with a pass_score"),
        (false, true) => members.fault("pass_label", "is given with a pass_score alone"),
        (true, true) | (false, false) => {}
    }
    Some(assembly)
}

/// The scores that candidates read, as the members of `entry` hold them.
fn scores_shown(entry: &mut Members<ApiError>) -> Option<ScoresShown> {
    let total_label = entry.required("total_label", candidate_label);
    let each = entry.optional("each", member::enumerated::<ShownEach>);
    let without_topic_label = entry.optional("without_topic_label", |value| {
        if each == Some(ShownEach::Topic) {
            candidate_label(value)
        } else {
            Err("is given with each as topic alone".to_owned())
        }
    });
    Some(ScoresShown {
        total_label: total_label?,
        each,
        without_topic_label,
    })
}

/// What the test parts and sections of an assembly read so far name.
#[derive(Default)]
struct Named {
    /// Their QTI identifiers.
    identifiers: HashSet<String>,
    /// Their question sets.
    question_sets: HashSet<SectionId>,
}

/// The test part of an assembly the members of `entry` hold, whose QTI
/// identifier, if stated, `named` must lack. The test shows explanations as
/// `explanations_shown` says.
fn part(
    entry: &mut Members<ApiError>,
    named: &mut Named,
    explanations_shown: ExplanationsShown,
) -> Option<AssemblyPart> {
    let title = entry.required("title", title);
    let qti_identifier = entry.optional("qti_identifier", |value| {
        outcome_identifier(value, &mut named.identifiers)
    });
    let rules = entry
        .optional_object("rules", |entry| Some(rules(entry, explanations_shown)))
        .unwrap_or_default();
    let sections = entry.required_each("sections", 1..=MAX_SECTIONS, |entry| {
        section(entry, named, explanations_shown)
    });
    Some(AssemblyPart {
        title: title?,
        qti_identifier,
        rules,
        sections: sections?,
    })
}

/// The section of an assembly the members of `entry` hold, or the question set
/// in its place, whose QTI identifier, if stated, and which itself `named`
/// must lack. The test shows explanations as `explanations_shown` says.
fn section(
    entry: &mut Members<ApiError>,
    named: &mut Named,
    explanations_shown: ExplanationsShown,
) -> Option<PartSection> {
    let mut is_set = false;
    let question_set = entry.optional("question_set", |value| {
        is_set = true;
        let set = member::identifier::<SectionId>(value)?;
        // Its item references, which it names itself, are unique in a test.
        if !named.question_sets.insert(set) {
            return Err("must not be that of another section: a test holds a set once".to_owned());
        }
        Ok(set)
    });
    if is_set {
        let version = entry.optional("version", version);
        let qti_identifier = entry.optional("qti_identifier", |value| {
            outcome_identifier(value, &mut named.identifiers)
        });
        let pass_score = entry.optional("pass_score", of_hundredths);
        return Some(PartSection::QuestionSet(SetInTest {
            question_set: question_set?,
            version,
            qti_identifier,
            pass_score,
        }));
    }
    let title = entry.required("title", title);
    let qti_identifier = entry.optional("qti_identifier", |value| {
        outcome_identifier(value, &mut named.identifiers)
    });
    let rules = entry
        .optional_object("rules", |entry| Some(rules(entry, explanations_shown)))
        .unwrap_or_default();
    let time_limit_seconds = entry.optional("time_limit_seconds", time_limit);
    let instructions = entry.optional("instructions", instructions);
    let pass_score = entry.optional("pass_score", of_hundredths);
    let items = entry.required_each("items", 1.., |entry| {
        let item = entry.required("item", member::identifier::<ItemId>);
        let version = entry.optional("version", version);
        item.map(|item| AssemblyItem { item, version })
    });
    let shuffle = entry.optional("shuffle", member::boolean);
    let held = items.as_ref().map_or(MAX_ITEMS, Vec::len);
    let select = entry.optional("select", |value| {
        member::integer_within(value, 1..=i32::try_from(held).unwrap_or(i32::MAX))
    });
    Some(PartSection::Stated(AssemblySection {
        title: title?,
        qti_identifier,
        time_limit_seconds,
        rules,
        instructions,
        pass_score,
        shuffle: shuffle.unwrap_or(false),
        select,
        items: items?,
    }))
}

/// The rules that the members of `entry` hold, of a test part or a section of
/// a test that shows explanations as `explanations_shown` says.
fn rules(entry: &mut Members<ApiError>, explanations_shown: ExplanationsShown) -> Rules {
    let rules = Rules {
        tries: entry.optional("tries", |value| {
            member::integer_within(value, 0..=MAX_TRIES)
        }),
        may_skip: entry.optional("may_skip", member::boolean),
        may_be_incomplete: entry.optional("may_be_incomplete", member::boolean),
        may_comment: entry.optional("may_comment", member::boolean),
        may_read_again: entry.optional("may_read_again", member::boolean),
        may_read_explanations: entry.optional("may_read_explanations", member::boolean),
        may_read_solutions: entry.optional("may_read_solutions", member::boolean),
    };
    // Where answers are submitted together, "the candidate can take one and
    // only one attempt at each item", and the two others are "only applicable
    // when the item is in a test-part with individual submission mode" (QTI
    // 3.0.1 information model, sections 2.8.2, 7.19.6, and 7.19.7).
    let without_effect = [
        ("tries", rules.tries.is_some_and(|tries| tries != 1)),
        ("may_skip", rules.may_skip == Some(false)),
        ("may_be_incomplete", rules.may_be_incomplete == Some(false)),
    ];
    for (name, is_stated) in without_effect {
        if is_stated && explanations_shown == ExplanationsShown::AfterTest {
            entry.fault(
                name,
                "holds no candidate where explanations_shown is after_test, since the answers are \
                 submitted together: state after_each_item",
            );
        }
    }
    rules
}

/// Instructions to candidates, as markup.
pub(in crate::content) fn instructions(value: &Value) -> Result<String, String> {
    let text = member::parsed::<Text>(value)?;
    if text.has_files() {
        return Err(
            "must hold no picture and no sound, which a test keeps no files for".to_owned(),
        );
    }
    Ok(text.to_string())
}

/// The QTI identifier of a test part or a section, which names the outcome of
/// its score, so it is not that of the test's, `SCORE`, nor of its pass
/// mark, `PASS`, nor one of `identifiers`, those of the others, to which it is added.
fn outcome_identifier(value: &Value, identifiers: &mut HashSet<String>) -> Result<String, String> {
    let identifier = member::parsed::<Identifier>(value)?.as_str().to_owned();
    if [SCORE, PASS].contains(&identifier.as_str()) {
        return Err(format!(
            "must not be {SCORE} or {PASS}, the outcomes of the test's score and of its pass mark"
        ));
    }
    if !identifiers.insert(identifier.clone()) {
        return Err("must not be that of another test part or section".to_owned());
    }
    Ok(identifier)
}

/// A time limit in seconds.
fn time_limit(value: &Value) -> Result<i32, String> {
    member::integer_within(value, 1..=MAX_TIME_LIMIT_SECONDS)
}

/// The label by which candidates read a score or whether they passed.
fn candidate_label(value: &Value) -> Result<String, String> {
    bounded(&member::string(value)?, MAX_LABEL_CHARACTERS).map_err(|error| error.to_string())
}

/// A title of a test, a test part, a section, or a question set.
pub(in crate::content) fn title(value: &Value) -> Result<String, String> {
    bounded(&member::string(value)?, MAX_TITLE_CHARACTERS).map_err(|error| error.to_string())
}
