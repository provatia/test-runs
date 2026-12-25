//! Results as documents of QTI Results Reporting 3.0, for a system that does
//! not know this one (`specs/platform/results-documents`): that of one
//! attempt, and those of an examination in a ZIP archive, which is written
//! and sent an attempt at a time.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::error::Error;
use std::io::{self, Write};
use std::mem;
use std::sync::{Arc, Mutex, PoisonError};

use axum::body::Body;
use axum::extract::State;
use axum::http::header::CONTENT_TYPE;
use axum::response::IntoResponse;
use futures_util::{StreamExt, stream};
use provatia_kernel_client::{
    AttemptId, Client, ContentDescription, ContentKind, OutcomeDescription, QtiIdentifier,
    QtiValue, RecordedItem, ResourceId, ResultStatus,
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
use zip::write::{SimpleFileOptions, StreamWriter};
use zip::{CompressionMethod, ZipWriter};

use super::endpoints::{completed, held_attempt, published_or_closed};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, authorized, change, held_scopes};
use crate::api::kernel;
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, Code, KernelProblems, Problem, ResultsReadProblems};
use crate::examinations::entries;
use crate::examinations::offered_test::described;
use crate::id::{self, CandidateRecordId, ExaminationId, OrganizationId};
use crate::marking;
use crate::records::AuditRecord;
use crate::state::ApiState;
use crate::text::time;
use crate::turns::SharedTurn;

/// The media type of a document of QTI Results Reporting.
const XML: &str = "application/xml";

#[utoipa::path(
    get,
    path = "/attempts/{attempt}/result/document",
    operation_id = "get_result_document",
    tag = "results",
    summary = "Retrieve the result of an attempt as a QTI document",
    description = "The current result of a completed attempt as an `assessmentResult` of QTI Results Reporting 3.0: the \
                   outcomes of the test and, for a request that also has `content:read`, each item presented with its \
                   responses, outcomes, template variables, tries, and time. The candidate is named by the identifier \
                   of the candidate record, and a file by its path in this API.",
    params(("attempt" = id::AttemptId, Path, description = "The attempt, completed")),
    responses(
        (status = 200, description = "The document", body = String, content_type = "application/xml"),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ResultsReadProblems,
        (status = 404, description = "No attempt of an examination of the organisation has the identifier, it names another type, or the attempt is not completed: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The candidate cancelled the result: `result_cancelled`", body = Problem, content_type = "application/problem+json"),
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
    let (entry, examination, cancelled) = held_attempt(&mut transaction, &attempt)
        .await?
        .ok_or_else(unknown)?;
    let settled = marking::list_settled_items(&mut transaction, &[&attempt]).await?;
    let client = kernel::client_in(&state, &mut transaction, organization).await?;
    transaction.commit().await?;
    if cancelled {
        let detail = format!("the result of {id} is cancelled, which the format cannot say");
        return Err(ApiError::new(Code::ResultCancelled, detail));
    }
    let mut documents = Documents {
        test: described(&state, &client, organization, &examination)
            .await
            .map_err(|error| kernel::failure(&error))?,
        client,
        organization,
        settled,
        with_items: held.contains(&Scope::ContentRead),
        ordered: HashMap::new(),
        state,
    };
    let result = documents.of(&attempt, entry.candidate_record).await?;
    let result = result.ok_or_else(unknown)?;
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
                   the audit trail. It is sent as it is written, an attempt at a time, so a failure of the kernel after \
                   the first ends the answer before the directory of the archive.",
    params(("examination" = ExaminationId, Path, description = "The examination")),
    responses(
        (status = 200, description = "The archive", body = Vec<u8>, content_type = "application/zip"),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ResultsReadProblems,
        (status = 404, description = "No examination of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The examination is a draft: `examination_not_published`", body = Problem, content_type = "application/problem+json"),
        KernelProblems,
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
    let named: Vec<&AttemptId> = attempts.iter().map(|(attempt, _)| attempt).collect();
    let settled = marking::list_settled_items(&mut transaction, &named).await?;
    let client = kernel::client_in(&state, &mut transaction, organization).await?;
    transaction.commit().await?;
    let database = state.database.clone();
    let mut archive = Archive {
        _turn: turn,
        documents: Documents {
            test: described(&state, &client, organization, &found)
                .await
                .map_err(|error| kernel::failure(&error))?,
            client,
            organization,
            settled,
            with_items: held.contains(&Scope::ContentRead),
            ordered: HashMap::new(),
            state,
        },
        attempts: attempts.into_iter(),
        zip: Some(Zip::default()),
    };
    // The first part is read before the answer begins, so that a kernel
    // that serves no request is answered with its problem.
    let first = archive.next_part().await?.unwrap_or_default();
    let rest = stream::unfold(Some(archive), async |archive| {
        let mut archive = archive?;
        match archive.next_part().await {
            Ok(part) => part.map(|part| (Ok(part), Some(archive))),
            Err(_) => Some((
                Err("the kernel failed before the last attempt".into()),
                None,
            )),
        }
    });
    let first = stream::once(async { Ok::<_, Box<dyn Error + Send + Sync>>(first) });
    let written = Body::from_stream(first.chain(rest));
    let access = Access::Scope(Scope::ResultsRead);
    change(&database, organization, actor, access, async |_| {
        let record = AuditRecord::new("examination.export_results", &examination);
        let answer = ([(CONTENT_TYPE, "application/zip")], written);
        Ok(Changed::recorded(answer, record))
    })
    .await
}

/// An archive that is being written.
struct Archive {
    _turn: SharedTurn,
    documents: Documents,
    /// The attempts not written yet, each with the record of its candidate.
    attempts: std::vec::IntoIter<(AttemptId, CandidateRecordId)>,
    /// The archive so far, until its directory is written.
    zip: Option<Zip>,
}

impl Archive {
    /// The bytes of the document of the next attempt that has a result, or,
    /// after the last, of the directory; `None` once that is written.
    async fn next_part(&mut self) -> Result<Option<Vec<u8>>, ApiError> {
        let mut found = None;
        for (attempt, record) in self.attempts.by_ref() {
            if let Some(result) = self.documents.of(&attempt, record).await? {
                found = Some((attempt, result));
                break;
            }
        }
        let Some(zip) = self.zip.take() else {
            return Ok(None);
        };
        // A long answer takes a while to write and to compress.
        let written = tokio::task::spawn_blocking(move || match found {
            Some((attempt, result)) => {
                (zip.with(&attempt, &result.to_xml())).map(|(zip, part)| (Some(zip), part))
            }
            None => zip.finished().map(|end| (None, end)),
        });
        let (zip, part) = written
            .await
            .map_err(io::Error::other)
            .flatten()
            .map_err(|error| {
                ApiError::internal(
                    "an archive of results could not be written",
                    [("error", json!(error.to_string()))],
                )
            })?;
        self.zip = zip;
        Ok(Some(part))
    }
}

/// A ZIP archive whose bytes are taken as they are written.
struct Zip {
    writer: ZipWriter<StreamWriter<Written>>,
    written: Written,
}

impl Default for Zip {
    fn default() -> Self {
        let written = Written::default();
        Self {
            writer: ZipWriter::new_stream(written.clone()),
            written,
        }
    }
}

impl Zip {
    /// The archive with `document`, of `attempt`, and the bytes it adds.
    fn with(mut self, attempt: &AttemptId, document: &str) -> io::Result<(Self, Vec<u8>)> {
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        let name = format!("{}.xml", attempt.as_str());
        self.writer.start_file(name, options)?;
        self.writer.write_all(document.as_bytes())?;
        self.writer.flush()?;
        let part = self.written.take();
        Ok((self, part))
    }

    /// The last bytes of the archive, its directory among them.
    fn finished(self) -> io::Result<Vec<u8>> {
        self.writer.finish()?;
        Ok(self.written.take())
    }
}

/// The bytes written and not taken yet.
#[derive(Clone, Default)]
struct Written(Arc<Mutex<Vec<u8>>>);

impl Written {
    fn take(&self) -> Vec<u8> {
        mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

impl Write for Written {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let mut written = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        written.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// What the documents of an examination's attempts are written from.
struct Documents {
    state: ApiState,
    client: Client,
    organization: OrganizationId,
    /// The description of the test.
    test: Arc<ContentDescription>,
    /// The items whose response a marker settled, each by its attempt and
    /// its key.
    settled: BTreeSet<(AttemptId, String)>,
    /// Whether the items are written.
    with_items: bool,
    /// The variables that each item version read so far declares ordered.
    ordered: HashMap<(String, u32), HashSet<Identifier>>,
}

impl Documents {
    /// The document of `attempt`, of the candidate of `record`, or `None` when
    /// it has no result.
    ///
    /// # Errors
    ///
    /// Returns the failure of the kernel.
    async fn of(
        &mut self,
        attempt: &AttemptId,
        record: CandidateRecordId,
    ) -> Result<Option<AssessmentResult>, ApiError> {
        // The answers are read only where they are written.
        let read = if self.with_items {
            let read = completed(self.client.get_result(attempt).await)?;
            read.map(|read| (read.revised_at, read.status, read.test_outcomes, read.items))
        } else {
            let read = completed(self.client.get_result_scores(attempt).await)?;
            read.map(|read| (read.revised_at, read.status, read.test_outcomes, Vec::new()))
        };
        let Some((revised_at, status, test_outcomes, items)) = read else {
            return Ok(None);
        };
        let datestamp = time(revised_at);
        Ok(Some(AssessmentResult {
            sourced_id: Some(identifier(&record.to_string())?),
            sessions: vec![SessionIdentifier {
                source_id: self.state.public_url.0.to_string(),
                identifier: identifier(attempt.as_str())?,
            }],
            test: Some(TestResult {
                identifier: identifier(self.test.qti_identifier.as_str())?,
                datestamp: datestamp.clone(),
                outcomes: outcomes(&self.test, &test_outcomes, attempt)?,
            }),
            items: self.items((attempt, status), &datestamp, &items).await?,
        }))
    }

    /// The result, as of `datestamp`, of each of `items`, which `attempt`, of
    /// a result of the status `status`, was presented.
    async fn items(
        &mut self,
        (attempt, status): (&AttemptId, ResultStatus),
        datestamp: &str,
        items: &[RecordedItem],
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
            let mut scored = described.outcomes.iter();
            let awaits_score = status == ResultStatus::PendingExternalScoring
                && scored.any(|outcome| outcome.external_scored.is_some())
                && !self.settled.contains(&(attempt.clone(), item.key.clone()));
            let mut responses = vec![
                counted("numAttempts", Single::Integer(item.num_attempts.into())),
                counted("duration", Single::Duration(item.duration)),
            ];
            responses.extend(variables(&item.responses, &ordered, attempt)?);
            // A key tells the instances of a reference presented more than
            // once apart by a number in brackets, which no identifier holds.
            let reference = item.key.split('[').next().unwrap_or_default();
            written.push(ItemResult {
                identifier: identifier(reference)?,
                sequence_index: Some(index + 1),
                datestamp: datestamp.to_owned(),
                session_status: if awaits_score {
                    SessionStatus::PendingExternalScoring
                } else {
                    SessionStatus::Final
                },
                responses,
                templates: variables(&item.template_values, &ordered, attempt)?,
                outcomes: outcomes(&described, &item.outcomes, attempt)?,
            });
        }
        Ok(written)
    }

    /// The variables that the version that scored `item` declares ordered,
    /// whose values are bound as those of a set are. The document of the item
    /// is read only where a value is a list, and once.
    async fn ordered(&mut self, item: &RecordedItem) -> Result<HashSet<Identifier>, ApiError> {
        let mut values = item.responses.values().chain(item.template_values.values());
        if !values.any(|value| value.0.get("list").is_some()) {
            return Ok(HashSet::new());
        }
        let key = (item.item.as_str().to_owned(), item.scored_version);
        if let Some(ordered) = self.ordered.get(&key) {
            return Ok(ordered.clone());
        }
        let content = ResourceId::from(key.0.clone());
        let document = self
            .client
            .read_content_version(ContentKind::Item, &content, key.1)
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
fn counted(name: &str, value: Single) -> Variable {
    Variable {
        identifier: name.parse().expect("the name of a built-in variable"),
        cardinality: Cardinality::Single,
        base_type: Some(value.base_type()),
        value: VariableValue::Single(value),
    }
}

/// The outcomes that `described` declares, in its order, with what it says of
/// each and the values `values` of `attempt`; then those it does not declare,
/// such as the built-in `completionStatus`.
fn outcomes(
    described: &ContentDescription,
    values: &BTreeMap<QtiIdentifier, QtiValue>,
    attempt: &AttemptId,
) -> Result<Vec<OutcomeVariable>, ApiError> {
    let null = QtiValue(Value::Null);
    let declared = described.outcomes.iter().map(|outcome| {
        let value = values.get(&outcome.identifier).unwrap_or(&null);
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
