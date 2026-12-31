//! The test outcomes a CAT engine sets, which staff give where it left one
//! out, or change (`specs/platform/results` "Giving an outcome a CAT engine
//! left out"). The kernel holds each value given, with who gave it as its
//! scorer, and why as its explanation.

use std::collections::BTreeSet;

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use provatia_api::{
    EntityTag, IfMatch, InvalidField, Members, RequestError, from_path, json_pointer,
};
use provatia_authoring::CohortScore;
use provatia_kernel_client::{
    AttemptResult, BaseType, Cardinality, Client, ContentDescription, ExternalScored,
    OutcomeDescription, ProblemCode, QtiValue, ScoredItem, SuppliedScore, SupplyScores, Tagged,
};
use serde::Serialize;
use serde_json::Value;
use sqlx::PgConnection;
use utoipa::ToSchema;

use super::candidate::least;
use super::endpoints::TestOutcome;
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, authorized, change};
use crate::api::kernel;
use crate::api::problem::{ApiError, KernelProblems};
use crate::cohort_scoring::standing_scale;
use crate::content::outcome_labels::label_of;
use crate::examinations::entries::{self, ReadOutcomes};
use crate::examinations::{self, Examination, needs};
use crate::id::{AttemptId, EntryId, ExaminationId, OrganizationId};
use crate::kernel::SETTLING_TIME;
use crate::marking::corrections;
use crate::records::{AuditRecord, unconfirmed};
use crate::state::ApiState;

/// The action of the audit record of an outcome asked of the kernel whose
/// answer was lost.
const UNCONFIRMED: &str = "outcome.supply_unconfirmed";

provatia_api::named_values! {
    /// The type of the numbers an outcome takes.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum NumberType("a type of number", "The type of the numbers an outcome takes.") {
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
pub(super) struct EngineOutcome {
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
    /// Whether it counts an answer by a score that a rescoring has changed
    /// since. A value given takes its place, the same one included.
    outdated: bool,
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
                let identifier = &outcome.identifier;
                Self {
                    identifier: identifier.as_str().to_owned(),
                    label: label_of(outcome),
                    number_type: NumberType::of(outcome),
                    minimum: outcome.minimum,
                    maximum: outcome.maximum,
                    awaited: result.awaiting_scores.contains(identifier),
                    outdated: result.outdated_outcomes.contains(identifier),
                }
            })
            .collect()
    }
}

/// The entity tag of `result`, of the test `description` describes, on which
/// staff give one of its outcomes in an examination that states `scores`: of
/// the value of each that staff may give, or that it is awaited or outdated,
/// and not of what marks and other scores change.
pub(super) fn entity_tag<Items>(
    result: &AttemptResult<Items>,
    description: &ContentDescription,
    scores: &[CohortScore],
) -> EntityTag {
    let given: Vec<_> = (description.outcomes.iter())
        .filter(|outcome| is_given_by_staff(description, outcome, scores))
        .map(|outcome| &outcome.identifier)
        .map(|outcome| {
            let is_awaited = result.awaiting_scores.contains(outcome);
            let is_outdated = result.outdated_outcomes.contains(outcome);
            let held = result.test_outcomes.get(outcome).map(|held| &held.0);
            (outcome.as_str(), is_awaited, is_outdated, held)
        })
        .collect();
    EntityTag::of_value(&given)
}

/// Whether a CAT engine computes a score of the test of `examination`, of
/// `organization`: one that a rescoring leaves as it was.
pub(super) async fn are_from_an_engine(
    state: &ApiState,
    client: &Client,
    organization: OrganizationId,
    examination: &Examination,
) -> Result<bool, ApiError> {
    let (test, version) = examination.settings.tested();
    let description = (state.descriptions)
        .of_test(client, organization, (&test, version))
        .await
        .map_err(|error| kernel::failure(&error))?;
    let scores = &examination.settings.cohort_scores;
    Ok(!description.adaptive_sections.is_empty()
        && (description.outcomes.iter())
            .any(|outcome| is_given_by_staff(&description, outcome, scores)))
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

/// How often a result is read to give it one outcome: again where it gained a
/// revision after it was read. Chosen, not measured.
const READINGS: usize = 3;

/// Whether `result` holds `value` for `outcome` already, or no value where
/// `value` is NULL. One that a rescoring outdated is given anew.
fn is_held<Items>(
    result: &AttemptResult<Items>,
    outcome: &OutcomeDescription,
    value: &QtiValue,
) -> bool {
    let is_value = |held: &QtiValue| {
        held == value || (held.number().is_some() && held.number() == value.number())
    };
    let held = result.test_outcomes.get(&outcome.identifier);
    ![&result.awaiting_scores, &result.outdated_outcomes]
        .iter()
        .any(|unsettled| unsettled.contains(&outcome.identifier))
        && held.map_or(value.is_null(), is_value)
}

/// A value of an outcome, as staff give it for one attempt.
struct GivenOutcome<'a> {
    attempt: &'a provatia_kernel_client::AttemptId,
    /// The kernel's entity tag of the result it is given on.
    read: &'a str,
    outcome: &'a str,
    value: &'a QtiValue,
    reason: Option<&'a str>,
}

/// Has the kernel take `given`, from `authenticated`, on the result as it was
/// read, and returns the key under which it is on record as `resource` until
/// the change is made, with the result that it leaves; or `None`, with nothing
/// taken, where the result has gained a revision since.
///
/// # Errors
///
/// Returns the failure of the request.
async fn have_taken(
    state: &ApiState,
    client: &Client,
    authenticated: &Authenticated,
    resource: &str,
    given: &GivenOutcome<'_>,
) -> Result<Option<(String, AttemptResult<Vec<ScoredItem>>)>, ApiError> {
    let supplied = SupplyScores {
        scorer: authenticated.staff_actor().to_string(),
        explanation: given.reason.map(str::to_owned),
        scores: vec![SuppliedScore {
            key: None,
            outcome: given.outcome.to_owned().into(),
            value: given.value.clone(),
        }],
    };
    // Of the reading too, so that a value given again after another is new.
    let written = serde_json::to_vec(&supplied).expect("scores are written as JSON");
    let asked = [
        given.attempt.as_str().as_bytes(),
        given.read.as_bytes(),
        &written,
    ];
    let key = provatia_api::fingerprint("give an outcome", &asked);
    let key = format!("give-outcome-{}", base16ct::lower::encode_string(&key));
    let taken = unconfirmed::ask(
        state.pool(),
        authenticated.organization(),
        authenticated.staff_actor(),
        &key,
        &AuditRecord::new(UNCONFIRMED, &resource),
        SETTLING_TIME,
        client.supply_external_scores_on(given.attempt, &supplied, &key, given.read),
    )
    .await?;
    match taken {
        Ok(result) => Ok(Some((key, result))),
        Err(error) if error.is_refused_with(&ProblemCode::PreconditionFailed) => Ok(None),
        Err(error) => Err(kernel::failure(&error)),
    }
}

/// The refusal of the member `member` of a request, for `detail`.
fn refused(member: &str, detail: String) -> ApiError {
    let field = InvalidField::new(json_pointer(&[member]), detail);
    RequestError::Invalid(vec![field]).into()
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
                   released. The same value again changes nothing, unless the outcome is `outdated`. The \
                   result's `revisions` hold each, with who gave it and why. It is given on the result as it was \
                   read, by its entity tag.",
    params(
        ("attempt" = AttemptId, Path, description = "The attempt, completed"),
        ("outcome" = String, Path, description = "The outcome's identifier, as `engine_outcomes` lists it, such as `THETA`"),
        IfMatch,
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
    if_match: IfMatch,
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
    let scores = &examination.settings.cohort_scores;
    // An outcome is named by the attempt whose result holds it.
    let resource = format!("{id}/outcomes/{identifier}");
    for _ in 0..READINGS {
        let Tagged { value: result, tag } =
            kernel::if_held(client.get_tagged_result_scores(&attempt).await)?
                .ok_or_else(unknown)?;
        let scored_by = (&examination.settings.tested().0, result.scored_test_version);
        let description = (state.descriptions)
            .of_test(&client, organization, scored_by)
            .await
            .map_err(|error| kernel::failure(&error))?;
        let outcome = description
            .outcome(&identifier)
            .filter(|outcome| is_given_by_staff(&description, outcome, scores))
            .ok_or_else(unknown)?;
        let value = value_of(outcome, &given.value)?;
        let changes = !is_held(&result, outcome, &value);
        if_match.check_put(&entity_tag(&result, &description, scores), !changes)?;
        if changes && entry.released_at.is_some() && given.reason.is_none() {
            return Err(refused(
                "reason",
                "is required, since the candidate has the result".to_owned(),
            ));
        }
        let asked = if changes {
            let given = GivenOutcome {
                attempt: &attempt,
                read: &tag,
                outcome: &identifier,
                value: &value,
                reason: given.reason.as_deref(),
            };
            let taken = have_taken(&state, &client, &authenticated, &resource, &given).await?;
            // The condition of the request is compared with what the result
            // holds now: what came first may be a mark, which refuses nobody.
            let Some(asked) = taken else { continue };
            Some(asked)
        } else {
            None
        };
        let answer = TestOutcome {
            identifier: identifier.clone(),
            value: Some(value.0),
            label: label_of(outcome),
            minimum: least(outcome),
            maximum: outcome.maximum,
            pass_score: outcome.mastery,
        };
        return change(
            &state.database,
            organization,
            actor,
            Access::Scope(Scope::ResultsWrite),
            async |transaction| {
                if let Some((asked, result)) = &asked {
                    let of = [(examination.id, entry.id)];
                    examinations::lock_shared(transaction, examination.id).await?;
                    entries::lock_each(transaction, &[entry.id]).await?;
                    unconfirmed::delete(transaction, asked).await?;
                    let read = ReadOutcomes::from(result);
                    entries::update_outcomes(transaction, &[&read]).await?;
                    standing_scale::make_due_of(transaction, &of).await?;
                    super::propagate(transaction, &of).await?;
                }
                Ok(Changed::recorded_if(
                    changes,
                    Json(answer),
                    AuditRecord::new("outcome.supply", &resource),
                ))
            },
        )
        .await;
    }
    Err(RequestError::PreconditionFailed.into())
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
    let changed: BTreeSet<(ExaminationId, EntryId)> = entries
        .values()
        .map(|entry| (entry.examination, entry.id))
        .collect();
    let changed: Vec<_> = changed.into_iter().collect();
    for (examination, _) in &changed {
        examinations::lock_shared(transaction, *examination).await?;
    }
    let entries: Vec<EntryId> = changed.iter().map(|(_, entry)| *entry).collect();
    entries::lock_each(transaction, &entries).await?;
    standing_scale::make_due_of(transaction, &changed).await?;
    super::propagate(transaction, &changed).await
}
