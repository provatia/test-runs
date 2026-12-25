//! The endpoints of the test templates: listed, read with their test parts
//! and sections, and filled with an author's questions as a test.

use std::collections::HashSet;

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use provatia_api::{Members, member};
use serde::Serialize;
use utoipa::ToSchema;

use super::making::{FilledSection, NamedQuestion, NamedSet, TestFromTemplate, make};
use super::{TEMPLATES, TemplateId, TemplateSummary, TestTemplate};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::authorize;
use crate::api::idempotency::IdempotencyKey;
use crate::api::problem::{
    ApiError, ContentReadProblems, ContentWriteChangeProblems, KernelProblems, Problem,
    ServiceProblems,
};
use crate::api::{Created, created, kernel};
use crate::content::endpoints::version;
use crate::content::question_sets::QuestionSetItem;
use crate::content::questions::storing::earlier;
use crate::content::test_assembly::endpoints::{Test, read, title};
use crate::content::test_storing::{MAX_ITEMS, MAX_SECTIONS};
use crate::id::{ItemId, SectionId};
use crate::state::ApiState;

/// The test templates of the release.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct TestTemplates {
    /// Each template, in the order they are offered, without its test parts.
    #[schema(value_type = Vec<TemplateSummary>)]
    templates: Vec<&'static TemplateSummary>,
}

#[utoipa::path(
    get,
    path = "/test-templates",
    operation_id = "list_test_templates",
    tag = "content",
    summary = "List the test templates",
    description = "The tests of testing programmes without their questions, from which an author makes a test with \
                   their own. They come with the release, the same for every organisation, and are listed all at once.",
    responses(
        (status = 200, description = "The templates", body = TestTemplates),
        ContentReadProblems,
        ServiceProblems,
    ),
    security(("staff_session" = ["content:read"]), ("platform_credential" = ["content:read"])),
)]
pub(crate) async fn list(
    State(state): State<ApiState>,
    authenticated: Authenticated,
) -> Result<Json<TestTemplates>, ApiError> {
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    authorize(state.pool(), organization, actor, Scope::ContentRead).await?;
    let templates = TEMPLATES.iter().map(|template| &template.summary).collect();
    Ok(Json(TestTemplates { templates }))
}

#[utoipa::path(
    get,
    path = "/test-templates/{template}",
    operation_id = "get_test_template",
    tag = "content",
    summary = "Retrieve a test template",
    description = "A template with the test parts and the sections of its test, their time limits, and what each \
                   section asks of its questions.",
    params(("template" = TemplateId, Path, description = "The template's identifier")),
    responses(
        (status = 200, description = "The template", body = TestTemplate),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ContentReadProblems,
        (status = 404, description = "No template of the release has the identifier: `not_found`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = ["content:read"]), ("platform_credential" = ["content:read"])),
)]
pub(crate) async fn get(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    template: Result<Path<String>, PathRejection>,
) -> Result<Json<&'static TestTemplate>, ApiError> {
    let Path(template) = template?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    authorize(state.pool(), organization, actor, Scope::ContentRead).await?;
    named(&template).map(Json)
}

#[utoipa::path(
    post,
    path = "/test-templates/{template}/tests",
    operation_id = "make_test_from_template",
    tag = "content",
    summary = "Make a test from a template",
    description = "Creates a test of the item bank that has the test parts, the times, the rules, and the scoring of a \
                   template, and in each of its sections the questions and the question sets named, in order, each in \
                   the version named or its latest at that moment. The questions of a section give together the \
                   points it asks for, or each those of its place where the section has places.",
    params(
        ("template" = TemplateId, Path, description = "The template's identifier"),
        IdempotencyKey,
    ),
    request_body(content = TestFromTemplate, content_type = "application/json"),
    responses(
        (status = 201, description = "The test, at version 1, or the one the first request with the idempotency key made, as of its latest version", body = Test, headers(("Location" = String, description = "The path of the test"))),
        (status = 400, description = "The path cannot be decoded, or the body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ContentWriteChangeProblems,
        (status = 404, description = "No template of the release has the identifier, or the test an earlier request with the idempotency key made was deleted since: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than 2 MiB: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not `application/json`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The body is invalid, names what the item bank lacks, or gives a section or a place other points than it asks for: `invalid_request`; the kernel refused the test: `invalid_content`; or the `Idempotency-Key` header names another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        KernelProblems,
    ),
    security(("staff_session" = ["content:write"]), ("platform_credential" = ["content:write"])),
)]
pub(crate) async fn make_test(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    template: Result<Path<String>, PathRejection>,
    key: IdempotencyKey,
    mut members: Members<ApiError>,
) -> Result<Created<Test>, ApiError> {
    let Path(template) = template?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let client = kernel::authorized(&state, organization, actor, Scope::ContentWrite).await?;
    let once = key.of(members.fingerprint("make test from template", &[template.as_bytes()]));
    let stated = stated(&mut members);
    let stated = members.finish(stated)?;
    // A repeat is answered also once a release has the template no more.
    let test = if let Some((test, _)) = earlier(&state, organization, &once).await? {
        test
    } else {
        let filled = (named(&template)?, stated);
        make((&state, &client), &authenticated, &once, filled).await?
    };
    let test = read(&state, &client, organization, test, None).await?;
    Ok(created(format!("/v1/tests/{}", test.id), test))
}

/// What `members` make a test of.
fn stated(members: &mut Members<ApiError>) -> Option<TestFromTemplate> {
    let title = members.required("title", title);
    let mut sets = HashSet::new();
    let sections = members.required_each("sections", 1..=MAX_SECTIONS, |entry| {
        let qti_identifier = entry.required("qti_identifier", member::string);
        let questions = entry.required_each("questions", 0..=MAX_ITEMS, |entry| {
            question(entry, &mut sets)
        });
        Some(FilledSection {
            qti_identifier: qti_identifier?,
            questions: questions?,
        })
    });
    Some(TestFromTemplate {
        title: title?,
        sections: sections?,
    })
}

/// The question or the question set that the members of `entry` name, which
/// is none of `sets`, those of the entries before it.
fn question(entry: &mut Members<ApiError>, sets: &mut HashSet<SectionId>) -> Option<NamedQuestion> {
    let mut is_set = false;
    let question_set = entry.optional("question_set", |value| {
        is_set = true;
        let set = member::identifier::<SectionId>(value)?;
        // Its item references, which it names itself, are unique in a test.
        if !sets.insert(set) {
            return Err("must not be that of another entry: a test holds a set once".to_owned());
        }
        Ok(set)
    });
    if is_set {
        let version = entry.optional("version", version);
        return question_set.map(|question_set| {
            NamedQuestion::QuestionSet(NamedSet {
                question_set,
                version,
            })
        });
    }
    let item = entry.required("item", member::identifier::<ItemId>);
    let version = entry.optional("version", version);
    item.map(|item| NamedQuestion::Item(QuestionSetItem { item, version }))
}

/// The template whose identifier is `template`.
///
/// # Errors
///
/// Answers 404 for one that the release does not have.
fn named(template: &str) -> Result<&'static TestTemplate, ApiError> {
    super::named(template)
        .ok_or_else(|| ApiError::not_found(format!("no test template is {template}")))
}
