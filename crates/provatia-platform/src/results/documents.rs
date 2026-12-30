//! Results as documents of QTI Results Reporting 3.0, for a system that does
//! not know this one (`specs/platform/results-documents`): that of one
//! attempt, and those of an examination in a ZIP archive, which is written
//! and sent an attempt at a time.

use std::collections::{BTreeMap, HashMap, HashSet};

use axum::extract::State;
use axum::http::header::CONTENT_TYPE;
use axum::response::IntoResponse;
use futures_util::stream;
use provatia_kernel_client::{
    self as kernel_client, AttemptId, Client, ContentDescription, ContentId, OutcomeDescription,
    QtiIdentifier, QtiValue,
};
use provatia_qti::results::{
    AssessmentResult, ItemResult, OutcomeVariable, SessionIdentifier, SessionStatus, TestResult,
    Variable,
};
use provatia_qti::{
    AssessmentItem, BaseType, Cardinality, File, Identifier, Single, VariableValue, View, Views,
    binding,
};
use serde_json::{Map, Value, json};

use super::endpoints::published_or_closed;
use super::files::{BegunFile, refuse_passing};
use super::of_attempt::held_attempt;
use super::standing::settle_items;
use super::{reference_of, settle};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, authorized, change, held_scopes};
use crate::api::kernel;
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, Code, KernelProblems, ReadingProblems};
use crate::archive::archive;
use crate::examinations::Examination;
use crate::examinations::entries::{self, DocumentedAttempt};
use crate::id::{self, ExaminationId, OrganizationId};
use crate::records::AuditRecord;
use crate::state::ApiState;
use crate::text::time;

/// The media type of a document of QTI Results Reporting.
const XML: &str = "application/xml";

#[utoipa::path(
    get,
    path = "/attempts/{attempt}/result/document",
    operation_id = "get_result_document",
    tag = "results",
    summary = "Retrieve the result of an attempt as a QTI document",
    description = "The current result of a completed attempt as an `assessmentResult` of QTI Results Reporting 3.0: the \
                   outcomes of the test and, for a request that also has `content:read`, each item presented, named by \
                   its reference in the test, with its responses, outcomes, template variables, tries, and time; \
                   `sequenceIndex` tells apart the results of one presented more than once. An outcome that rests on a \
                   score still awaited has no value, and an item that awaits one the `sessionStatus` \
                   `pendingExternalScoring`. Each `datestamp` is the time of the revision, by which the later of two \
                   documents of an attempt is known. The candidate is named by the identifier of the candidate record, \
                   the attempt by its own, with the address of the assessment platform as its `sourceID`, and a file by \
                   its path in this API. No name, reference, access need, comment, or right answer is in it: the \
                   `attempt_id` of the exported table says whose it is. A receiver that validates it may read the line \
                   breaks of an answer as spaces, by the type the schema gives a value; the result of the attempt keeps \
                   them.",
    params(("attempt" = id::AttemptId, Path, description = "The attempt, completed")),
    responses(
        (status = 200, description = "The document", body = String, content_type = "application/xml"),
        (status = 404, description = "No attempt of an examination of the organisation has the identifier, it names another type, or the attempt is not completed: `not_found`"),
        (status = 409, description = "The candidate cancelled the result: `result_cancelled`; or no result of its examination counts while that is rescored: `rescoring_in_progress`; or while its cohort scores are computed: `cohort_scoring_in_progress`"),
        KernelProblems,
    ),
    security(("staff_session" = ["results:read"]), ("platform_credential" = ["results:read"])),
)]
pub(crate) async fn get(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(id): PathId<id::AttemptId>,
) -> Result<impl IntoResponse, ApiError> {
    let attempt = AttemptId::from(id.to_string());
    let organization = authenticated.organization();
    let unknown = || ApiError::not_found(format!("no completed attempt is {id}"));
    let (mut transaction, held) = authorized(
        state.pool(),
        organization,
        authenticated.actor(),
        Scope::ResultsRead,
    )
    .await?;
    let of = held_attempt(&mut transaction, &attempt)
        .await?
        .ok_or_else(unknown)?;
    let client = kernel::client_in(&state, &mut transaction, organization).await?;
    transaction.commit().await?;
    if of.attempt.cancelled() {
        let detail = format!("the result of {id} is cancelled, which the format cannot say");
        return Err(ApiError::new(Code::ResultCancelled, detail));
    }
    refuse_passing(of.examination.id, of.examination.held_back)?;
    let mut documents = Documents {
        examination: of.examination,
        client,
        organization,
        with_items: held.contains(&Scope::ContentRead),
        ordered: HashMap::new(),
        state,
    };
    let documented = DocumentedAttempt {
        attempt: of.attempt,
        candidate_record: of.entry.candidate_record,
    };
    let result = documents.of(&documented).await?.ok_or_else(unknown)?;
    Ok(([(CONTENT_TYPE, XML)], result.to_xml()))
}

#[utoipa::path(
    get,
    path = "/examinations/{examination}/results/documents",
    operation_id = "export_result_documents",
    tag = "results",
    summary = "Export the results of an examination as QTI documents",
    description = "A ZIP archive of the document of each completed attempt of a published or closed examination, as \
                   `GET /v1/attempts/{attempt}/result/document` returns it to the same request, named by the attempt's \
                   identifier. Cancelled results and those of withdrawn entries are left out. The export is recorded in \
                   the audit trail. It is sent as it is written, an attempt at a time: a failure of the kernel after \
                   the first, or a rescoring or a computation of the cohort scores that began or ended since, ends the \
                   answer before the directory of the archive.",
    params(("examination" = ExaminationId, Path, description = "The examination")),
    responses(
        (status = 200, description = "The archive", body = Vec<u8>, content_type = "application/zip"),
        (status = 409, description = "The examination is a draft: `examination_not_published`; or no result of it counts while it is rescored: `rescoring_in_progress`; or while its cohort scores are computed: `cohort_scoring_in_progress`"),
        ReadingProblems,
    ),
    security(("staff_session" = ["results:read"]), ("platform_credential" = ["results:read"])),
)]
pub(crate) async fn export(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(examination): PathId<ExaminationId>,
) -> Result<impl IntoResponse, ApiError> {
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let read = (examination, Scope::ResultsRead);
    let turn = super::turn(&state, organization).await?;
    let (mut transaction, found, _) =
        published_or_closed(&state, organization, actor, read).await?;
    let held = held_scopes(&mut transaction, actor).await?;
    let attempts = entries::list_documented_attempts(&mut transaction, examination).await?;
    let of = (organization, examination);
    let file = BegunFile::begin(&mut transaction, &state.database, of).await?;
    let client = kernel::client_in(&state, &mut transaction, organization).await?;
    transaction.commit().await?;
    let database = state.database.clone();
    let documents = Documents {
        examination: found,
        client,
        organization,
        with_items: held.contains(&Scope::ContentRead),
        ordered: HashMap::new(),
        state,
    };
    let writing = (documents, attempts.into_iter(), turn);
    let files = stream::try_unfold(writing, async |(mut documents, mut attempts, turn)| {
        for documented in attempts.by_ref() {
            if let Some(result) = documents.of(&documented).await? {
                let file = (
                    format!("{}.xml", documented.attempt.id.as_str()),
                    result.to_xml().into_bytes(),
                );
                return Ok(Some((file, (documents, attempts, turn))));
            }
        }
        Ok::<_, ApiError>(None)
    });
    let written = archive(file.of(files)).await?;
    let access = Access::Scope(Scope::ResultsRead);
    change(&database, organization, actor, access, async |_| {
        let record = AuditRecord::new("examination.export_results", &examination);
        let answer = ([(CONTENT_TYPE, "application/zip")], written);
        Ok(Changed::recorded(answer, record))
    })
    .await
}

/// What the documents of an examination's attempts are written from.
struct Documents {
    state: ApiState,
    client: Client,
    organization: OrganizationId,
    examination: Examination,
    /// Whether the items are written.
    with_items: bool,
    /// The variables that each item version read so far declares ordered.
    ordered: HashMap<(String, u32), HashSet<Identifier>>,
}

impl Documents {
    /// The document of `documented`, or `None` when it has no result.
    async fn of(
        &mut self,
        documented: &DocumentedAttempt,
    ) -> Result<Option<AssessmentResult>, ApiError> {
        let of = &documented.attempt;
        let attempt = &of.id;
        // The answers are read only where they are written.
        let read = if self.with_items {
            let read = kernel::if_held(self.client.get_result(attempt).await)?;
            read.map(|mut read| {
                settle(&mut read, &self.examination, of);
                settle_items(&mut read.items, &self.examination, of);
                let revision = (read.scored_test_version, read.revised_at);
                let outcomes = (read.test_outcomes, read.unsettled_outcomes);
                (revision, outcomes, read.items)
            })
        } else {
            let read = kernel::if_held(self.client.get_result_scores(attempt).await)?;
            read.map(|mut read| {
                settle(&mut read, &self.examination, of);
                let revision = (read.scored_test_version, read.revised_at);
                let outcomes = (read.test_outcomes, read.unsettled_outcomes);
                (revision, outcomes, Vec::new())
            })
        };
        let Some(((version, revised_at), (values, unsettled), items)) = read else {
            return Ok(None);
        };
        let (test, _) = self.examination.settings.tested();
        let test = (self.state.descriptions)
            .of_test(&self.client, self.organization, (&test, version))
            .await
            .map_err(|error| kernel::failure(&error))?;
        let datestamp = time(revised_at);
        Ok(Some(AssessmentResult {
            sourced_id: Some(identifier(&documented.candidate_record.to_string())?),
            sessions: vec![SessionIdentifier {
                source_id: self.state.public_url.0.to_string(),
                identifier: identifier(attempt.as_str())?,
            }],
            test: Some(TestResult {
                identifier: identifier(test.qti_identifier.as_str())?,
                datestamp: datestamp.clone(),
                outcomes: outcomes(&test, (&values, &unsettled), attempt)?,
            }),
            items: self.items(attempt, &datestamp, &items).await?,
        }))
    }

    /// The result, as of `datestamp`, of each of `items`, which `attempt` was
    /// presented.
    async fn items(
        &mut self,
        attempt: &AttemptId,
        datestamp: &str,
        items: &[kernel_client::ItemResult],
    ) -> Result<Vec<ItemResult>, ApiError> {
        let mut written = Vec::with_capacity(items.len());
        for (index, item) in items.iter().enumerate() {
            let version = (&item.item, item.scored_version);
            let described = self
                .state
                .descriptions
                .of_item(&self.client, self.organization, version)
                .await
                .map_err(|error| kernel::failure(&error))?;
            let ordered = self.ordered(item).await?;
            let mut responses = vec![
                built_in(
                    "numAttempts",
                    Single::Integer(item.num_attempts.cast_signed()),
                ),
                built_in("duration", Single::Duration(item.duration)),
            ];
            responses.extend(variables(&item.responses, &ordered, attempt)?);
            written.push(ItemResult {
                identifier: identifier(reference_of(&item.key))?,
                sequence_index: Some(index + 1),
                datestamp: datestamp.to_owned(),
                session_status: if item.awaiting_scores.is_empty() {
                    SessionStatus::Final
                } else {
                    SessionStatus::PendingExternalScoring
                },
                responses,
                templates: variables(&item.template_values, &ordered, attempt)?,
                outcomes: outcomes(
                    &described,
                    (&item.outcomes, &item.unsettled_outcomes),
                    attempt,
                )?,
            });
        }
        Ok(written)
    }

    /// The variables that the version that scored `item` declares ordered,
    /// whose values are bound as those of a set are. The document of the item
    /// is read only where a value is a list, and once.
    async fn ordered(
        &mut self,
        item: &kernel_client::ItemResult,
    ) -> Result<HashSet<Identifier>, ApiError> {
        let mut values = item.responses.values().chain(item.template_values.values());
        if !values.any(|value| value.0.get("list").is_some()) {
            return Ok(HashSet::new());
        }
        let key = (item.item.as_str().to_owned(), item.scored_version);
        if let Some(ordered) = self.ordered.get(&key) {
            return Ok(ordered.clone());
        }
        let content = ContentId::from(key.0.clone());
        let document = self
            .client
            .read_content_version(&content, key.1)
            .await
            .map_err(|error| kernel::failure(&error))?;
        let ordered = document
            .and_then(|document| String::from_utf8(document).ok())
            .and_then(|document| AssessmentItem::read(&document).ok())
            .map_or_default(|item| ordered_in(&item));
        self.ordered.insert(key, ordered.clone());
        Ok(ordered)
    }
}

/// What `item` declares of ordered cardinality.
fn ordered_in(item: &AssessmentItem) -> HashSet<Identifier> {
    let responses = item.response_declarations.iter();
    let responses = responses.map(|declared| (&declared.identifier, declared.cardinality));
    let templates = item.template_declarations.iter();
    let templates = templates.map(|declared| (&declared.identifier, declared.cardinality));
    responses
        .chain(templates)
        .filter(|(_, cardinality)| *cardinality == Cardinality::Ordered)
        .map(|(identifier, _)| identifier.clone())
        .collect()
}

/// The built-in variable `name`, of the value `value`.
fn built_in(name: &str, value: Single) -> Variable {
    Variable {
        identifier: name.parse().expect("the name of a built-in variable"),
        cardinality: Cardinality::Single,
        base_type: Some(value.base_type()),
        value: VariableValue::Single(value),
    }
}

/// The outcomes that `described` declares, in its order, with what it says of
/// each and the values `values` of `attempt`, NULL for one that rests on a
/// score still `awaited`; then those it does not declare, such as the built-in
/// `completionStatus`.
fn outcomes(
    described: &ContentDescription,
    (values, awaited): (&BTreeMap<QtiIdentifier, QtiValue>, &[QtiIdentifier]),
    attempt: &AttemptId,
) -> Result<Vec<OutcomeVariable>, ApiError> {
    let null = QtiValue(Value::Null);
    let declared = described.outcomes.iter().map(|outcome| {
        let settled = super::settled(values, awaited, &outcome.identifier);
        let value = settled.unwrap_or(&null);
        let views = outcome.view.as_ref().map(|names| {
            let views = names.iter().filter_map(|name| View::from_token(name));
            Views(views.collect())
        });
        let (cardinality, base_type) = declared_as(outcome)?;
        Ok(OutcomeVariable {
            variable: variable(
                &outcome.identifier,
                value,
                (cardinality, base_type),
                attempt,
            )?,
            views,
            interpretation: outcome.interpretation.clone(),
            normal_maximum: outcome.maximum,
        })
    });
    let others = values
        .iter()
        .filter(|(name, _)| described.outcome(name.as_str()).is_none())
        .map(|(name, value)| {
            Ok(OutcomeVariable {
                variable: variable(name, value, bound_as(value), attempt)?,
                views: None,
                interpretation: None,
                normal_maximum: None,
            })
        });
    declared.chain(others).collect()
}

/// The variables of `values`, of `attempt`, of which `ordered` names those of
/// ordered cardinality.
fn variables(
    values: &BTreeMap<QtiIdentifier, QtiValue>,
    ordered: &HashSet<Identifier>,
    attempt: &AttemptId,
) -> Result<Vec<Variable>, ApiError> {
    values
        .iter()
        .map(|(name, value)| {
            let (mut cardinality, base_type) = bound_as(value);
            let is_ordered = ordered.iter().any(|each| each.as_str() == name.as_str());
            if is_ordered && cardinality == Cardinality::Multiple {
                cardinality = Cardinality::Ordered;
            }
            variable(name, value, (cardinality, base_type), attempt)
        })
        .collect()
}

/// How many values a variable holds, and of which type.
type Kind = (Cardinality, Option<BaseType>);

/// What `outcome` declares, in the words of QTI.
fn declared_as(outcome: &OutcomeDescription) -> Result<Kind, ApiError> {
    let name = |value: Value| value.as_str().unwrap_or_default().to_owned();
    let cardinality = name(json!(outcome.cardinality));
    let cardinality = Cardinality::from_token(&cardinality).ok_or_else(|| {
        ApiError::internal(
            "the kernel described an outcome of a cardinality the assessment platform does not know",
            [("cardinality", json!(cardinality))],
        )
    })?;
    let base_type = outcome.base_type.map(|base_type| name(json!(base_type)));
    Ok((
        cardinality,
        base_type.and_then(|name| BaseType::from_token(&name)),
    ))
}

/// What the binding `value` says of its variable: a list may be a set or in
/// order, and NULL is of no type.
fn bound_as(value: &QtiValue) -> Kind {
    let named = |member: &str| {
        let typed = value.0.get(member)?.as_object()?;
        BaseType::from_token(typed.keys().next()?)
    };
    if value.0.get("list").is_some() {
        (Cardinality::Multiple, named("list"))
    } else if value.0.get("record").is_some() {
        (Cardinality::Record, None)
    } else {
        (Cardinality::Single, named("base"))
    }
}

/// The variable `name` of `attempt`, of the kind `kind`, whose value `value`
/// binds. A file is named by its path in the API.
fn variable(
    name: &QtiIdentifier,
    value: &QtiValue,
    (cardinality, base_type): Kind,
    attempt: &AttemptId,
) -> Result<Variable, ApiError> {
    let mut file = |file: &Map<String, Value>| {
        let id = file.get("id")?.as_str()?;
        Some(File {
            reference: format!("/v1/attempts/{}/files/{id}", attempt.as_str()),
            media_type: file.get("mime")?.as_str()?.parse().ok()?,
            name: None,
        })
    };
    let read = if value.0.is_null() {
        VariableValue::Null
    } else {
        binding::from_json_with_files(&value.0, cardinality, base_type, &mut file).map_err(
            // The error holds what the candidate answered, which no log does.
            |_| {
                ApiError::internal(
                    "the kernel gave a value that is no binding of its variable",
                    [
                        ("variable", json!(name.as_str())),
                        ("attempt", json!(attempt.as_str())),
                        ("cardinality", json!(cardinality.token())),
                    ],
                )
            },
        )?
    };
    Ok(Variable {
        identifier: identifier(name.as_str())?,
        cardinality,
        base_type,
        value: read,
    })
}

/// `name`, which the kernel or the assessment platform gives as an
/// identifier.
fn identifier(name: &str) -> Result<Identifier, ApiError> {
    name.parse().map_err(|_| {
        ApiError::internal(
            "a result names what is no identifier",
            [("name", json!(name))],
        )
    })
}
