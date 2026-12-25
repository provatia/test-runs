//! The test outcomes a CAT engine sets, which staff give where it left one
//! out (`specs/platform/results` "Giving an outcome a CAT engine left out").
//! The kernel holds each value given, with who gave it as its scorer.

use std::collections::BTreeSet;

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use provatia_api::{InvalidField, Members, from_path, json_pointer};
use provatia_kernel_client::{
    AttemptResult, BaseType, Cardinality, ContentDescription, ExternalScored, OutcomeDescription,
    OutcomeScore, QtiValue, SupplyScores,
};
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use utoipa::ToSchema;

use super::endpoints::{TestOutcome, completed};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, authorized, change};
use crate::api::kernel;
use crate::api::problem::{
    ApiError, JsonProblems, KernelProblems, Problem, ResultsWriteChangeProblems,
};
use crate::cohort_scoring::{self, settings::CohortScore};
use crate::examinations;
use crate::examinations::entries;
use crate::examinations::offered_test::described;
use crate::id::{AttemptId, ExaminationId};
use crate::marking::marks::endpoints::outcome_value;
use crate::records::{AuditRecord, unconfirmed};
use crate::state::ApiState;

/// The action of the audit record of an outcome asked of the kernel whose
/// answer was lost.
const UNCONFIRMED: &str = "outcome.supply_unconfirmed";

provatia_api::named_values! {
    /// The type of the numbers an outcome takes.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum NumberType(
        "a type of number",
        "The type of the numbers an outcome takes: any number, or whole ones."
    ) {
        /// Any number.
        Float = "float",
        /// A whole number.
        Integer = "integer",
    }
}

impl NumberType {
    /// The type of the numbers `outcome` takes, `None` when it is no single
    /// number.
    fn of(outcome: &OutcomeDescription) -> Option<Self> {
        match (outcome.cardinality, outcome.base_type) {
            (Cardinality::Single, Some(BaseType::Float)) => Some(Self::Float),
            (Cardinality::Single, Some(BaseType::Integer)) => Some(Self::Integer),
            _ => None,
        }
    }
}

/// An outcome of the test that its CAT engine sets, and that staff may give.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct EngineOutcome {
    /// The outcome's identifier, such as `THETA`.
    identifier: String,
    /// What the test says it means, its `interpretation`, when it does.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    label: Option<String>,
    /// The numbers it takes; absent for an outcome that is no single number,
    /// which takes only `null`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    number_type: Option<NumberType>,
    /// The least value it takes, when declared.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    minimum: Option<f64>,
    /// The greatest value it takes, when declared.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    maximum: Option<f64>,
    /// Whether the result awaits it, since the engine left it out and no one
    /// has given it.
    awaited: bool,
}

impl EngineOutcome {
    /// Those of `result`, of the test `description` describes, in the order
    /// declared, for an examination that states `scores`.
    pub(super) fn list<Items>(
        result: &AttemptResult<Items>,
        description: &ContentDescription,
        scores: &[CohortScore],
    ) -> Vec<Self> {
        description
            .outcomes
            .iter()
            .filter(|outcome| is_given_by_staff(outcome, scores))
            .map(|outcome| {
                Self::new(
                    outcome,
                    result.awaiting_scores.contains(&outcome.identifier),
                )
            })
            .collect()
    }

    fn new(outcome: &OutcomeDescription, awaited: bool) -> Self {
        Self {
            identifier: outcome.identifier.as_str().to_owned(),
            label: outcome.interpretation.clone(),
            number_type: NumberType::of(outcome),
            minimum: outcome.minimum,
            maximum: outcome.maximum,
            awaited,
        }
    }
}

/// Whether staff may give `outcome`: a CAT engine sets it, and none of
/// `scores`, the cohort scores of the examination, targets it.
fn is_given_by_staff(outcome: &OutcomeDescription, scores: &[CohortScore]) -> bool {
    outcome.external_scored == Some(ExternalScored::ExternalMachine)
        && !super::is_target(outcome.identifier.as_str(), scores)
}

/// A value for an outcome a CAT engine left out.
#[derive(Debug, ToSchema)]
pub(crate) struct GiveOutcome {
    /// A number of the outcome's type within its range; or `null`, by which
    /// the candidate has no such score, and the result goes without it.
    #[expect(dead_code, reason = "the schema of the member, which `give` reads")]
    #[schema(value_type = Option<f64>)]
    value: Value,
}

/// `given` as a value of `outcome`: a number it takes, or NULL.
fn value_of(outcome: &OutcomeDescription, given: &Value) -> Result<QtiValue, ApiError> {
    if given.is_null() {
        return Ok(QtiValue(json!({ "base": null })));
    }
    let read = if NumberType::of(outcome).is_some() {
        outcome_value(outcome, given)
    } else {
        Err("must be null, since the outcome is no single number".to_owned())
    };
    read.map_err(|detail| {
        provatia_api::RequestError::Invalid(vec![InvalidField::new(
            json_pointer(&["value"]),
            detail,
        )])
        .into()
    })
}

#[utoipa::path(
    put,
    path = "/attempts/{attempt}/result/outcomes/{outcome}",
    operation_id = "give_result_outcome",
    tag = "results",
    summary = "Give an outcome a CAT engine left out",
    description = "Gives an outcome of the test, declared `externalMachine` and the target of no cohort score, a \
                   number, or `null`, by which the candidate has no such score and the result goes without it. A \
                   result lists these outcomes as `engine_outcomes`. One with the status `awaiting_outcome` is \
                   final once none of them is `awaited` and no response of it awaits a mark. A value given again, before a \
                   release or after it, replaces the earlier one, or the one the engine set, and the same value \
                   again changes nothing.",
    params(
        ("attempt" = AttemptId, Path, description = "The attempt, completed"),
        ("outcome" = String, Path, description = "The outcome's identifier, as `engine_outcomes` lists it, such as `THETA`"),
    ),
    request_body(content = GiveOutcome, content_type = "application/json"),
    responses(
        (status = 200, description = "The outcome with its value", body = TestOutcome),
        (status = 400, description = "The path or the body cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ResultsWriteChangeProblems,
        (status = 404, description = "No completed attempt of an examination of the organisation has the identifier, it names another type, or the test declares no such outcome for staff to give: `not_found`", body = Problem, content_type = "application/problem+json"),
        JsonProblems,
        (status = 422, description = "The value is neither a number of the outcome's type within its range nor `null`: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        KernelProblems,
    ),
    security(("staff_session" = ["results:write"]), ("platform_credential" = ["results:write"])),
)]
pub(crate) async fn give(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    path: Result<Path<(String, String)>, PathRejection>,
    mut members: Members<ApiError>,
) -> Result<Json<TestOutcome>, ApiError> {
    let Path((attempt, identifier)) = path?;
    let id: AttemptId = from_path(&attempt)?;
    let given = members.required("value", |value| Ok(value.clone()));
    let given = members.finish(given)?;
    let attempt = provatia_kernel_client::AttemptId::from(id.to_string());
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let unknown = || {
        ApiError::not_found(format!(
            "no completed attempt {id} has an outcome {identifier} for staff to give"
        ))
    };
    let (mut transaction, _) =
        authorized(state.pool(), organization, actor, Scope::ResultsWrite).await?;
    let entry = entries::load_by_attempt(&mut transaction, &attempt)
        .await?
        .ok_or_else(unknown)?;
    let examination = examinations::load(&mut transaction, entry.examination)
        .await?
        .ok_or_else(unknown)?;
    let client = kernel::client_in(&state, &mut transaction, organization).await?;
    transaction.commit().await?;
    let failed = |error| kernel::failure(&error);
    let description = described(&state, &client, organization, &examination)
        .await
        .map_err(failed)?;
    let outcome = description
        .outcome(&identifier)
        .filter(|outcome| is_given_by_staff(outcome, &examination.cohort_scores))
        .ok_or_else(unknown)?;
    let value = value_of(outcome, &given)?;
    let result = completed(client.get_result_scores(&attempt).await)?.ok_or_else(unknown)?;
    let awaited = result.awaiting_scores.contains(&outcome.identifier);
    let held = result.test_outcomes.get(&outcome.identifier);
    let is_given = |held: &QtiValue| {
        *held == value || (held.number().is_some() && held.number() == value.number())
    };
    let changes = awaited || !held.map_or(given.is_null(), is_given);
    let mut kernel_key = String::new();
    if changes {
        // Of the revision read, so that a request sent twice adds one.
        let key = provatia_api::fingerprint(
            "give an outcome",
            &[
                attempt.as_str().as_bytes(),
                &result.revision.to_be_bytes(),
                identifier.as_bytes(),
                value.0.to_string().as_bytes(),
            ],
        );
        let supplied = SupplyScores {
            scorer: &authenticated.staff_actor().to_string(),
            scores: &[OutcomeScore {
                key: None,
                outcome: &identifier,
                value: &value,
            }],
        };
        kernel_key = format!("give-outcome-{}", base16ct::lower::encode_string(&key));
        unconfirmed::ask(
            state.pool(),
            organization,
            authenticated.staff_actor(),
            &kernel_key,
            &AuditRecord::new(UNCONFIRMED, &id),
            client.supply_external_scores(&attempt, &supplied, &kernel_key),
        )
        .await?
        .map_err(failed)?;
    }
    let answer = TestOutcome {
        identifier: identifier.clone(),
        value: value.0,
        maximum: outcome.maximum,
    };
    change(
        &state.database,
        organization,
        actor,
        Access::Scope(Scope::ResultsWrite),
        async |transaction| {
            if changes {
                unconfirmed::delete(transaction, &kernel_key).await?;
                entries::remove_awaiting_outcome(transaction, &attempt, &identifier).await?;
                cohort_scoring::make_due(transaction, &[examination.id]).await?;
            }
            Ok(Changed::recorded_if(
                changes,
                Json(answer),
                AuditRecord::new("outcome.supply", &id),
            ))
        },
    )
    .await
}

/// Makes the cohort scores due again of each examination of an attempt among
/// `lost`, the audit records of what was asked of the kernel with its answer
/// lost, by action and resource, that was given an outcome: the kernel may
/// have it, and a score may be computed from it. `transaction` acts for their
/// organisation.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn settle_unconfirmed(
    transaction: &mut PgConnection,
    lost: &[(String, String)],
) -> Result<(), sqlx::Error> {
    let attempts: Vec<provatia_kernel_client::AttemptId> = lost
        .iter()
        .filter(|(action, _)| action == UNCONFIRMED)
        .map(|(_, attempt)| attempt.clone().into())
        .collect();
    let entries = entries::list_by_attempt(transaction, &attempts).await?;
    let examinations: Vec<ExaminationId> = entries
        .values()
        .map(|entry| entry.examination)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    cohort_scoring::make_due(transaction, &examinations).await
}
