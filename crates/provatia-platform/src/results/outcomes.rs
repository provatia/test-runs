//! The test outcomes a CAT engine sets, which staff give where it left one
//! out, or change (`specs/platform/results` "Giving an outcome a CAT engine
//! left out"). The kernel holds each value given, with who gave it as its
//! scorer, and why as its explanation.

use std::collections::BTreeSet;

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use provatia_api::{InvalidField, Members, from_path, json_pointer};
use provatia_authoring::CohortScore;
use provatia_kernel_client::{
    AttemptResult, BaseType, Cardinality, ContentDescription, ExternalScored, OutcomeDescription,
    OutcomeScore, QtiValue, SupplyScores,
};
use serde::Serialize;
use serde_json::Value;
use sqlx::PgConnection;
use utoipa::ToSchema;

use super::endpoints::{TestOutcome, completed};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, authorized, change};
use crate::api::kernel;
use crate::api::problem::{ApiError, KernelProblems};
use crate::cohort_scoring;
use crate::examinations;
use crate::examinations::entries;
use crate::examinations::needs;
use crate::id::{AttemptId, ExaminationId};
use crate::marking::corrections;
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
    pub(crate) fn of(outcome: &OutcomeDescription) -> Option<Self> {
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
            .filter(|outcome| is_given_by_staff(description, outcome, scores))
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

/// Whether staff may give `outcome`, of the test `description` describes, for
/// one attempt: a CAT engine sets it, and none of `scores`, the cohort scores
/// of the examination, targets it. A score from elsewhere is given to the
/// entry.
fn is_given_by_staff(
    description: &ContentDescription,
    outcome: &OutcomeDescription,
    scores: &[CohortScore],
) -> bool {
    outcome.external_scored == Some(ExternalScored::ExternalMachine)
        && !super::is_target(outcome.identifier.as_str(), scores)
        && !needs::is_needed(description, outcome, scores)
}

/// A value for an outcome that a CAT engine sets.
#[derive(Debug, ToSchema)]
struct GiveOutcome {
    /// A number of the outcome's type within its range; or `null`, by which
    /// the candidate has no such score, and the result goes without it.
    #[schema(value_type = Option<f64>)]
    value: Value,
    /// Why, of 1 to 2,000 characters, none a control character but tabs and
    /// line breaks; required for a change once the entry's results are
    /// released.
    #[schema(required = false, nullable = false, min_length = 1, max_length = 2000)]
    reason: Option<String>,
}

impl GiveOutcome {
    /// The request `members` hold.
    fn read(mut members: Members<ApiError>) -> Result<Self, ApiError> {
        let value = members.required("value", |value| Ok(value.clone()));
        let reason = members.optional("reason", corrections::reason);
        members.finish(value.map(|value| Self { value, reason }))
    }
}

/// `given` as a value of `outcome`: a number it takes, or NULL.
fn value_of(outcome: &OutcomeDescription, given: &Value) -> Result<QtiValue, ApiError> {
    let read = if given.is_null() || NumberType::of(outcome).is_some() {
        needs::value_of(outcome, outcome.minimum, given)
    } else {
        Err("must be null, since the outcome is no single number".to_owned())
    };
    read.map_err(|detail| refused("value", detail))
}

/// The idempotency key of giving `attempt`, whose result is as of `revision`,
/// `value` for `outcome` with `reason`, so that a request sent twice adds one
/// revision.
fn kernel_key(
    attempt: &provatia_kernel_client::AttemptId,
    revision: u32,
    outcome: &str,
    value: &QtiValue,
    reason: Option<&str>,
) -> String {
    let key = provatia_api::fingerprint(
        "give an outcome",
        &[
            attempt.as_str().as_bytes(),
            &revision.to_be_bytes(),
            outcome.as_bytes(),
            value.0.to_string().as_bytes(),
            reason.unwrap_or_default().as_bytes(),
        ],
    );
    format!("give-outcome-{}", base16ct::lower::encode_string(&key))
}

/// The refusal of the member `member` of a request, for `detail`.
fn refused(member: &str, detail: String) -> ApiError {
    let field = InvalidField::new(json_pointer(&[member]), detail);
    provatia_api::RequestError::Invalid(vec![field]).into()
}

#[utoipa::path(
    put,
    path = "/attempts/{attempt}/result/outcomes/{outcome}",
    operation_id = "give_result_outcome",
    tag = "results",
    summary = "Give an outcome a CAT engine left out",
    description = "Gives an outcome of the test that its CAT engine sets a number, or `null`, by which the candidate \
                   has no such score and the result goes without it. A result lists these outcomes as \
                   `engine_outcomes`. One with the status `awaiting_outcome` is final once it awaits no score, one \
                   from elsewhere that its entry holds included, and no mark. A value given again replaces the \
                   earlier one, or the one the CAT engine set, which takes a `reason` once the entry's results are \
                   released, and the same value again changes nothing. The result's `revisions` hold each, with who \
                   gave it and why.",
    params(
        ("attempt" = AttemptId, Path, description = "The attempt, completed"),
        ("outcome" = String, Path, description = "The outcome's identifier, as `engine_outcomes` lists it, such as `THETA`"),
    ),
    request_body(content = GiveOutcome, content_type = "application/json"),
    responses(
        (status = 200, description = "The outcome with its value", body = TestOutcome),
        (status = 404, description = "No completed attempt of an examination of the organisation has the identifier, it names another type, or the test declares no such outcome for staff to give: `not_found`"),
        (status = 422, description = "The value is neither a number of the outcome's type within its range nor `null`, the reason is of a length outside its bounds, or a value that changes a released result has none: `invalid_request`"),
        KernelProblems,
    ),
    security(("staff_session" = ["results:write"]), ("platform_credential" = ["results:write"])),
)]
pub(crate) async fn give(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    path: Result<Path<(String, String)>, PathRejection>,
    members: Members<ApiError>,
) -> Result<Json<TestOutcome>, ApiError> {
    let Path((attempt, identifier)) = path?;
    let id: AttemptId = from_path(&attempt)?;
    let given = GiveOutcome::read(members)?;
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
    let result = completed(client.get_result_scores(&attempt).await)?.ok_or_else(unknown)?;
    let scored_by = (&examination.settings.tested().0, result.scored_test_version);
    let description = (state.descriptions)
        .of_test(&client, organization, scored_by)
        .await
        .map_err(failed)?;
    let outcome = description
        .outcome(&identifier)
        .filter(|outcome| {
            is_given_by_staff(&description, outcome, &examination.settings.cohort_scores)
        })
        .ok_or_else(unknown)?;
    let value = value_of(outcome, &given.value)?;
    let awaited = result.awaiting_scores.contains(&outcome.identifier);
    let held = result.test_outcomes.get(&outcome.identifier);
    let is_given = |held: &QtiValue| {
        *held == value || (held.number().is_some() && held.number() == value.number())
    };
    let changes = awaited || !held.map_or(given.value.is_null(), is_given);
    if changes && entry.released_at.is_some() && given.reason.is_none() {
        return Err(refused(
            "reason",
            "is required, since the candidate has the result".to_owned(),
        ));
    }
    // An outcome is named by the attempt whose result holds it.
    let resource = format!("{id}/outcomes/{identifier}");
    let reason = given.reason.as_deref();
    let key = kernel_key(&attempt, result.revision, &identifier, &value, reason);
    if changes {
        let supplied = SupplyScores {
            scorer: &authenticated.staff_actor().to_string(),
            explanation: reason,
            scores: &[OutcomeScore {
                key: None,
                outcome: &identifier,
                value: &value,
            }],
        };
        unconfirmed::ask(
            state.pool(),
            organization,
            authenticated.staff_actor(),
            &key,
            &AuditRecord::new(UNCONFIRMED, &resource),
            client.supply_external_scores(&attempt, &supplied, &key),
        )
        .await?
        .map_err(failed)?;
    }
    let answer = TestOutcome {
        identifier: identifier.clone(),
        value: Some(value.0),
        maximum: outcome.maximum,
    };
    change(
        &state.database,
        organization,
        actor,
        Access::Scope(Scope::ResultsWrite),
        async |transaction| {
            if changes {
                unconfirmed::delete(transaction, &key).await?;
                entries::remove_awaiting_outcome(transaction, &attempt, &identifier).await?;
                cohort_scoring::make_due(transaction, &[examination.id]).await?;
            }
            Ok(Changed::recorded_if(
                changes,
                Json(answer),
                AuditRecord::new("outcome.supply", &resource),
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
pub(crate) async fn settle_unconfirmed(
    transaction: &mut PgConnection,
    lost: &[(String, String)],
) -> Result<(), sqlx::Error> {
    let attempts: Vec<provatia_kernel_client::AttemptId> = lost
        .iter()
        .filter(|(action, _)| action == UNCONFIRMED)
        .filter_map(|(_, outcome)| outcome.split_once('/'))
        .map(|(attempt, _)| attempt.to_owned().into())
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
