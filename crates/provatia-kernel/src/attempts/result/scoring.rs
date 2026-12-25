//! External scoring: a client with `results:score` supplies the values of
//! outcomes that items of a result, or its test, declare externally scored,
//! by a person (`human`) or another program (`externalMachine`), with the
//! opaque identifier of who scored them; the test's outcomes are processed
//! again, and the result gains one revision, or none when a score is refused.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::slice;
use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use provatia_api::member;
use provatia_qti::binding::{from_json, to_json};
use provatia_qti::{OutcomeDeclaration, Single, VariableValue};
use provatia_qti_runtime::{ExternalScore, ItemContent, ItemKey, ItemSession, TestContent};
use provatia_service::log;
use serde_json::Value;
use utoipa::ToSchema;

use super::super::AttemptState;
use super::super::session::{AttemptSession, Restore};
use super::stored::StoredScore;
use super::{AttemptResult, Change, load, not_found, revise};

use crate::api::body::Members;
use crate::api::idempotency::{Claim, IdempotencyKey};
use crate::api::problem::{ApiCredentialProblems, ApiError, Invalid, Problem};
use crate::content::cache::ContentCache;
use crate::database::Transaction;
use crate::events::EventActor;
use crate::id::AttemptId;
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;
use crate::timestamps::timestamp;
use provatia_api::QtiValue;

/// The scores one request supplies at most: over four times the 23 that the
/// reference simulation of TKA states over its cohort, the most of any. It
/// bounds the item sessions a request writes at once, and what `change` adds
/// to each read of the result.
const MAX_SCORES: usize = 100;

/// The longest explanation of the scores of a request, in characters.
const MAX_EXPLANATION_CHARACTERS: usize = 2_000;

/// A request to supply external scores.
#[derive(Debug, ToSchema)]
struct SupplyScores {
    /// Who gave the scores: opaque to the kernel, from 1 to 255 characters.
    #[schema(min_length = 1, max_length = 255)]
    scorer: String,
    /// Why, in the words of who gave them, of 1 to 2,000 characters.
    #[schema(required = false, nullable = false, min_length = 1, max_length = 2_000)]
    explanation: Option<String>,
    /// The scores, no two of one outcome.
    #[schema(min_items = 1, max_items = 100)]
    scores: Vec<SuppliedScore>,
}

/// The score of one outcome.
#[derive(Debug, ToSchema)]
struct SuppliedScore {
    /// The key of the item, as the result names it, of 1 to 255
    /// characters; absent for an outcome of the test.
    #[schema(required = false, nullable = false, min_length = 1, max_length = 255)]
    key: Option<String>,
    /// The identifier of the outcome variable, which the item, or the test,
    /// declares externally scored, of 1 to 255 characters.
    #[schema(min_length = 1, max_length = 255)]
    outcome: String,
    /// The score, in the JSON binding of QTI values: of the outcome's
    /// declared cardinality and base type, and within its declared
    /// `normal-minimum` and `normal-maximum`; NULL only for an outcome of the
    /// test, which it settles with no value.
    #[schema(value_type = QtiValue)]
    value: Value,
}

impl SupplyScores {
    fn read(mut members: Members) -> Result<Self, ApiError> {
        let scorer = members.required("scorer", member::short_string);
        let explanation = members.optional("explanation", |value| {
            member::lines(value, MAX_EXPLANATION_CHARACTERS)
        });
        let supplied = members.required_each("scores", 1..=MAX_SCORES, |score| {
            let key = score.optional("key", member::short_string);
            let outcome = score.required("outcome", member::short_string);
            let value = score.required("value", |value| Ok(value.clone()));
            let (outcome, value) = outcome.zip(value)?;
            Some(SuppliedScore {
                key,
                outcome,
                value,
            })
        });
        members.finish(scorer.zip(supplied).map(|(scorer, supplied)| Self {
            scorer,
            explanation,
            scores: supplied,
        }))
    }
}

#[utoipa::path(
    post,
    path = "/attempts/{attempt}/result/scores",
    operation_id = "supply_external_scores",
    tag = "results",
    summary = "Supply external scores",
    description = "Takes the scores a person or another program gave outcomes that items of the result, or its \
                   test where a score names no item, declare externally scored, `human` or `externalMachine`, \
                   with who gave them and, where the request says it, why, all or none; NULL settles an outcome of \
                   the test with no value. The test's outcomes are processed again, and the result gains one \
                   revision, `external_score`, or `external_score_corrected` when one of the outcomes had a score \
                   supplied before; the revision that supplies the last missing score makes the result final.",
    params(
        ("attempt" = AttemptId, Path, description = "The attempt"),
        ("Idempotency-Key" = Option<String>, Header, nullable = false, description = "Makes a repeated request act on nothing; see the API conventions"),
    ),
    request_body(content = SupplyScores, content_type = "application/json"),
    responses(
        (status = 200, description = "The result, as of the revision recording the scores, or as it is for a repeated request", body = AttemptResult),
        (status = 400, description = "The path cannot be decoded, or the body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such attempt, an identifier of another type, or an attempt not completed: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than the endpoint accepts, which the API conventions give: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not `application/json`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "A member of the body or the idempotency key is invalid, and no score is taken: a key names no item of the result, an outcome is not externally scored or is named twice, or a value is not of its type, is NULL for an item's outcome, or lies outside its range: `invalid_request`, `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["results:score"])),
)]
pub(crate) async fn supply(
    credential: Credential,
    State(cache): State<Arc<ContentCache>>,
    idempotency_key: IdempotencyKey,
    attempt: Result<Path<String>, PathRejection>,
    body: Result<Members, ApiError>,
) -> Result<Json<AttemptResult>, ApiError> {
    credential.require(Scope::ResultsScore)?;
    let id: AttemptId = provatia_api::from_path(&attempt?.0)?;
    let members = body?;
    let fingerprint = members.fingerprint("supply external scores", &[id.to_string().as_bytes()]);
    let request = SupplyScores::read(members)?;
    let (mut transaction, mut attempt) = AttemptSession::begin(
        &credential.database,
        &cache,
        (credential.tenant, id),
        Restore::All,
    )
    .await?;
    if attempt.record.state != AttemptState::Completed {
        return Err(not_found(id));
    }
    let claim = idempotency_key
        .claim(&mut transaction, credential.tenant, &fingerprint, id.uuid())
        .await?;
    if let Claim::New = claim {
        score(&mut transaction, &mut attempt, request, credential.actor()).await?;
    }
    let result = load(&mut transaction, id, None)
        .await?
        .ok_or_else(|| not_found(id))?;
    transaction.commit().await?;
    Ok(Json(result))
}

/// Takes the scores `request` supplies into `attempt`, completed and restored
/// with every item, as `actor`, and writes the item sessions, the record, and
/// a revision of the result.
///
/// # Errors
///
/// Refuses the request, naming each score that [`read_score`] refuses or
/// whose outcome one before it scores (`invalid_request`).
async fn score(
    transaction: &mut Transaction,
    attempt: &mut AttemptSession,
    request: SupplyScores,
    actor: EventActor,
) -> Result<(), ApiError> {
    let mut scores: Vec<ExternalScore> = Vec::with_capacity(request.scores.len());
    let mut stored = Vec::with_capacity(request.scores.len());
    let mut items = BTreeSet::new();
    let mut corrected = false;
    let mut refused = Vec::new();
    for (place, supplied) in request.scores.iter().enumerate() {
        let read = read_score(attempt, supplied).and_then(|read| {
            let is_repeated = scores.iter().any(|score| {
                (&score.key, &score.outcome) == (&read.score.key, &read.score.outcome)
            });
            if is_repeated {
                return Err(("outcome", "is scored twice in the request".to_owned()));
            }
            Ok(read)
        });
        match read {
            Ok(read) => {
                items.extend(read.item);
                corrected |= read.corrected;
                stored.push(read.stored);
                scores.push(read.score);
            }
            Err((member, detail)) => refused.push(Invalid::field(
                provatia_api::json_pointer(&["scores", &place.to_string(), member]),
                detail,
            )),
        }
    }
    if !refused.is_empty() {
        return Err(ApiError::invalid_request(refused));
    }
    let presented = attempt.presented();
    attempt
        .session
        .score_externally(
            &attempt.record.content,
            timestamp(attempt.record.now),
            scores,
        )
        .map_err(|rejection| {
            let detail = log::chain(&rejection);
            ApiError::invalid_request(vec![Invalid::field("/scores", detail)])
        })?;
    attempt
        .update_items_keeping_revision(transaction, items)
        .await?;
    attempt.update_record(transaction).await?;
    let change = Change::ExternalScore {
        scorer: request.scorer,
        explanation: request.explanation,
        scores: stored,
        corrected,
    };
    revise(transaction, attempt, &presented, change, actor).await
}

/// What is wrong with a score: its member at fault, and why.
type Fault = (&'static str, String);

/// A score as [`read_score`] reads it.
struct ReadScore {
    /// The score, as the session takes it.
    score: ExternalScore,
    /// The score, as the revision records it.
    stored: StoredScore,
    /// The plan index of its item, or `None` for an outcome of the test.
    item: Option<usize>,
    /// Whether it replaces a score supplied before.
    corrected: bool,
}

/// Reads `supplied` for `attempt`, completed and restored with every item.
///
/// # Errors
///
/// Refuses, with the member at fault and why, a key that names no item of
/// the result, an outcome that the item, or the test, does not declare
/// externally scored, and a value of another type, NULL for an outcome of an
/// item, or out of the outcome's range.
fn read_score(attempt: &AttemptSession, supplied: &SuppliedScore) -> Result<ReadScore, Fault> {
    let content: &TestContent = &attempt.record.content;
    let item = match &supplied.key {
        Some(key) => Some(
            presented_item(attempt, key)
                .ok_or_else(|| ("key", "is not the key of an item of the result".to_owned()))?,
        ),
        None => None,
    };
    let declarations = item.as_ref().map_or_else(
        || &content.test().outcome_declarations,
        |(_, _, item, _)| &item.item().outcome_declarations,
    );
    let declaration = declarations
        .iter()
        .find(|declaration| {
            declaration.identifier.as_str() == supplied.outcome
                && declaration.external_scored.is_some()
        })
        .ok_or_else(|| {
            let declarer = if item.is_some() { "item" } else { "test" };
            let detail = format!("is not an outcome the {declarer} declares externally scored");
            ("outcome", detail)
        })?;
    let (cardinality, base_type) = (declaration.cardinality, declaration.base_type);
    let value = from_json(&supplied.value, cardinality, base_type)
        .map_err(|error| ("value", log::chain(&error)))?;
    if item.is_some() && value.is_null() {
        let detail = "is NULL, which settles an outcome of the test alone";
        return Err(("value", detail.to_owned()));
    }
    if let Some(detail) = outside_range(declaration, &value) {
        return Err(("value", detail));
    }
    let outcome = declaration.identifier.clone();
    let awaits = match &item {
        Some((_, _, item, session)) => session
            .awaiting_external_scores(item)
            .iter()
            .any(|(awaiting, _)| **awaiting == outcome),
        None => attempt
            .session
            .awaiting_external_test_scores(content)
            .contains(&&outcome),
    };
    let (item, key) = item.map(|(index, key, _, _)| (index, key)).unzip();
    Ok(ReadScore {
        stored: StoredScore {
            key: key.as_ref().map(ItemKey::to_string),
            outcome: outcome.clone(),
            value: to_json(&value, cardinality),
        },
        score: ExternalScore {
            key,
            outcome,
            value,
        },
        item,
        corrected: !awaits,
    })
}

/// The item of the result of `attempt` that `key` names, with its plan
/// index, its key, its content, and its session.
fn presented_item<'a>(
    attempt: &'a AttemptSession,
    key: &str,
) -> Option<(usize, ItemKey, &'a ItemContent, Cow<'a, ItemSession>)> {
    let key: ItemKey = key.parse().ok()?;
    let index = attempt
        .index_of(&key)
        .filter(|index| attempt.was_presented(*index))?;
    // An item presented has its content and its session.
    let (content, session) = attempt.item(&key).ok()?;
    Some((index, key, content, session))
}

/// Why `value` lies outside the range of the outcome `declaration`: a float
/// that is not finite (`NaN`, `INF`, `-INF`), or a number beyond its
/// `normal-minimum` or `normal-maximum`; `None` when it lies within it or
/// the outcome is not numeric.
pub(in super::super) fn outside_range(
    declaration: &OutcomeDeclaration,
    value: &VariableValue,
) -> Option<String> {
    let singles = match value {
        VariableValue::Single(single) => slice::from_ref(single),
        VariableValue::Multiple(singles) | VariableValue::Ordered(singles) => singles,
        VariableValue::Null | VariableValue::Record(_) => &[],
    };
    singles.iter().find_map(|single| {
        let number = match single {
            Single::Integer(integer) => {
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "an integer score is compared with the bounds, which are floats"
                )]
                let number = *integer as f64;
                number
            }
            Single::Float(float) if !float.is_finite() => {
                return Some(format!("{float} is not a finite number"));
            }
            Single::Float(float) => *float,
            _ => return None,
        };
        if let Some(maximum) = declaration
            .normal_maximum
            .as_ref()
            .filter(|maximum| number > *maximum.value())
        {
            return Some(format!("{number} exceeds the declared maximum {maximum}"));
        }
        declaration
            .normal_minimum
            .as_ref()
            .filter(|minimum| number < *minimum.value())
            .map(|minimum| format!("{number} is below the declared minimum {minimum}"))
    })
}
