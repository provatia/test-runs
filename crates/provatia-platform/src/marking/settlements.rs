//! What its marks and its corrections give a response: another mark to await,
//! adjudication, or a score for each outcome, which the kernel takes.
//!
//! The marks and the corrections are stored before the kernel is told, and
//! the response is [`Settling`](ResponseState::Settling) until the kernel
//! holds the scores they give: the request that gave the last one sends them
//! at once, and the queue's worker what such a request left, as when the
//! kernel was gone. Nothing changes them meanwhile, since a response takes no
//! mark and no correction while it is settling. A mark or a correction whose
//! scores the kernel refuses, as when a rescoring has narrowed the range of
//! an outcome, is kept with why, and counts as none from then on.

use provatia_api::EntityTag;
use provatia_kernel_client::{Client, OutcomeScore, ProblemCode, QtiValue, RequestError};
use provatia_qti::decimal;
use provatia_service::log;
use serde_json::json;
use sqlx::PgConnection;
use time::OffsetDateTime;

use super::corrections::{self, Correction};
use super::marks::{self, Mark};
use super::outcome_values::OutcomeValues;
use super::settings::{MarkingSettings, Resolution};
use super::{HeldResponse, ResponseState};
use crate::cohort_scoring;
use crate::decimals::settled;
use crate::examinations;
use crate::id::{OrganizationId, ResponseToMarkId};
use crate::kernel::{Tenant, TenantError, if_held, supply_scores};
use crate::queue::Kind;
use crate::records::event_type::EventType;
use crate::records::{self, Actor};
use crate::state::ApiState;

/// The score that `marks`, those of a response that count, in the order they
/// were given, give each outcome under `settings`, or `None` while they give
/// none.
pub(crate) fn scores(settings: MarkingSettings, marks: &[Mark]) -> Option<OutcomeValues> {
    match (settings, marks) {
        (MarkingSettings::TwoMarkers { .. }, [_]) => None,
        (
            MarkingSettings::TwoMarkers {
                tolerance,
                resolution,
            },
            [first, second],
        ) => first
            .values
            .iter()
            .map(|(outcome, value)| {
                let two = (value, second.values.get(outcome)?);
                Some((outcome.clone(), resolved(two, tolerance, resolution)?))
            })
            .collect(),
        (_, marks) => marks.last().map(|mark| mark.values.clone()),
    }
}

/// The score that two marks of one outcome give by `resolution` when they
/// differ by no more than `tolerance`; `None` when they differ by more, and when
/// the mean of two whole numbers is none.
fn resolved(
    (first, second): (&QtiValue, &QtiValue),
    tolerance: f64,
    resolution: Resolution,
) -> Option<QtiValue> {
    let (one, other) = (first.number()?, second.number()?);
    if settled(decimal::difference(one, other).abs()) > settled(tolerance) {
        return None;
    }
    match resolution {
        Resolution::Higher => Some(if one >= other { first } else { second }.clone()),
        Resolution::Mean => mean(first, second),
    }
}

/// The mean of `first` and `second`, two numbers of one base type, when the
/// type holds it.
fn mean(first: &QtiValue, second: &QtiValue) -> Option<QtiValue> {
    if first == second {
        return Some(first.clone());
    }
    let integer = |value: &QtiValue| value.0["base"]["integer"].as_i64();
    if let (Some(one), Some(other)) = (integer(first), integer(second)) {
        let whole = (one ^ other) & 1 == 0;
        return whole
            .then(|| QtiValue(json!({ "base": { "integer": i64::midpoint(one, other) } })));
    }
    let (one, other) = (first.number()?, second.number()?);
    let mean = decimal::sum(&[one / 2.0, other / 2.0]);
    Some(QtiValue(json!({ "base": { "float": mean } })))
}

/// The marks and the corrections of a response that count, each in the order
/// they were given.
pub(crate) struct Given {
    marks: Vec<Mark>,
    corrections: Vec<Correction>,
}

impl Given {
    /// What `response`, of the organisation `transaction` acts for, is given.
    pub(crate) async fn load(
        transaction: &mut PgConnection,
        response: ResponseToMarkId,
    ) -> Result<Self, sqlx::Error> {
        let mut corrections = corrections::list(transaction, &[response]).await?;
        corrections.retain(|correction| correction.refusal.is_none());
        Ok(Self {
            marks: marks::list_counted(transaction, response).await?,
            corrections,
        })
    }

    /// The score of each outcome under `settings`: what the marks give, but
    /// where a correction has replaced it.
    pub(crate) fn scores(&self, settings: MarkingSettings) -> OutcomeValues {
        let mut scores = scores(settings, &self.marks).unwrap_or_default();
        for correction in &self.corrections {
            scores.insert(correction.outcome.clone(), correction.value.clone());
        }
        scores
    }

    /// The entity tag of what a correction is made on: of the marks and the
    /// corrections that count, of which each stays as it was given.
    pub(crate) fn entity_tag(&self) -> EntityTag {
        let marks = self.marks.iter().map(|mark| mark.id.to_string());
        let corrections = self.corrections.iter().map(|given| given.id.to_string());
        EntityTag::of_value(&marks.chain(corrections).collect::<Vec<_>>())
    }
}

/// When the first of the scores that wait for the kernel in the organisation
/// `transaction` acts for are due, or `None` when none are.
pub(crate) async fn load_due(
    transaction: &mut PgConnection,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar("SELECT min(scores_due_at) FROM responses")
        .fetch_one(transaction)
        .await
}

/// Sends the kernel the scores of each response of `tenant` that are due.
///
/// # Errors
///
/// As [`Tenant::each`].
pub async fn send_due(tenant: &Tenant) -> Result<(), TenantError> {
    let due: Vec<ResponseToMarkId> = tenant
        .read(async |transaction| {
            sqlx::query_scalar(
                "SELECT response_id FROM responses WHERE scores_due_at <= now()
                 ORDER BY scores_due_at, response_id",
            )
            .fetch_all(transaction)
            .await
        })
        .await?;
    tenant
        .each(Kind::Marks, due, ToString::to_string, send)
        .await
}

/// Sends the kernel the scores of `response`, of `organization`, which a
/// request has just given. Those that the kernel does not take now stay due,
/// and the queue sends them.
pub(crate) async fn send_at_once(
    state: &ApiState,
    organization: OrganizationId,
    response: ResponseToMarkId,
) {
    if let Err(error) = send(&state.tenant(organization), &response).await {
        log::warning(
            "the scores of a response wait for the kernel, which the queue asks again",
            [
                ("organization", json!(organization)),
                ("response", json!(response)),
                ("error", json!(log::chain(&error))),
            ],
        );
    }
}

/// Has the kernel hold the scores of `response`, of `tenant`, when it is
/// settling, and settles it, in the name of who gave the last mark or
/// correction. Where the kernel refuses them, that one counts no more: the
/// response awaits a mark again, or keeps the score it had.
async fn send(tenant: &Tenant, response: &ResponseToMarkId) -> Result<(), TenantError> {
    let mut transaction = tenant.begin().await?;
    let held = super::load(&mut transaction, *response).await?;
    // It may be erased since, or settled by another that sends it.
    let Some(held) = held.filter(|held| held.state == ResponseState::Settling) else {
        return Ok(());
    };
    let Some(examination) = examinations::load(&mut transaction, held.examination).await? else {
        return Ok(());
    };
    let given = Given::load(&mut transaction, held.id).await?;
    let client = tenant.client_in(&mut transaction).await?;
    transaction.commit().await?;
    let scores = given.scores(examination.settings.marking);
    let mark = given.marks.last().expect("a settling response is marked");
    let last = match given.corrections.last() {
        Some(correction) => correction.id.to_string(),
        None => mark.id.to_string(),
    };
    let refusal = match supply(client, &held, (&last, &scores)).await {
        Err(RequestError::Problem(problem)) if problem.code == ProblemCode::InvalidRequest => {
            let faults: Vec<String> = problem.errors.into_iter().map(|one| one.detail).collect();
            Some(faults.join("; "))
        }
        supplied => {
            supplied?;
            None
        }
    };
    let mut transaction = tenant.begin().await?;
    cohort_scoring::lock_scored(&mut transaction, held.examination).await?;
    if super::lock(&mut transaction, held.id).await?.as_ref() != Some(&held) {
        return Ok(());
    }
    let (state, event, by) = match (given.corrections.last(), refusal) {
        (None, None) => {
            let event = held.event(EventType::ResponseSettled, ResponseState::Settled);
            (ResponseState::Settled, Some(event), mark.marked_by)
        }
        (Some(correction), None) => {
            let event = held.event(EventType::ScoreCorrected, ResponseState::Settled);
            (ResponseState::Settled, Some(event), correction.corrected_by)
        }
        (None, Some(why)) => {
            marks::update_refusal(&mut transaction, mark.id, &why).await?;
            let state = ResponseState::awaiting(given.marks.len() - 1);
            (state, held.sent_to_adjudication(state), mark.marked_by)
        }
        (Some(correction), Some(why)) => {
            corrections::update_refusal(&mut transaction, correction.id, &why).await?;
            (ResponseState::Settled, None, correction.corrected_by)
        }
    };
    super::update_state(&mut transaction, held.id, state).await?;
    cohort_scoring::make_due_after_settlement(&mut transaction, held.examination).await?;
    let (actor, events) = (Actor::from_staff(by), event.as_slice());
    records::write(&mut transaction, tenant.organization, actor, &[], events).await?;
    transaction.commit().await?;
    Ok(())
}

/// Has the kernel take each of `scores` that the result of `response` does not
/// hold, which its mark or correction `last` gave, with the response's
/// identifier as their scorer identifier. An attempt erased in the kernel since
/// has none.
///
/// # Errors
///
/// Returns the kernel's refusal, or the failure of a request to it.
async fn supply(
    client: &Client,
    response: &HeldResponse,
    (last, scores): (&str, &OutcomeValues),
) -> Result<(), RequestError> {
    let Some((_, item)) = if_held(super::scored_item(client, response).await)? else {
        return Ok(());
    };
    let is_held = |outcome: &str, score: &QtiValue| {
        (item.outcomes.iter())
            .find(|(identifier, _)| identifier.as_str() == outcome)
            .is_some_and(|(identifier, held)| {
                held.number() == score.number() && !item.awaiting_scores.contains(identifier)
            })
    };
    let missing: Vec<OutcomeScore<'_>> = scores
        .iter()
        .filter(|(outcome, score)| !is_held(outcome, score))
        .map(|(outcome, value)| OutcomeScore {
            key: Some(&response.key),
            outcome,
            value,
        })
        .collect();
    // Of the mark or the correction, so that one of the request and the queue
    // that is late takes back no later correction.
    let identifier = response.id.to_string();
    let (attempt, cause) = (&response.attempt, last.as_bytes());
    supply_scores(client, attempt, cause, (&identifier, None), &missing).await
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mark of `number` for an outcome of base type `float`.
    fn float(number: f64) -> QtiValue {
        QtiValue(json!({ "base": { "float": number } }))
    }

    /// A mark of `number` for an outcome of base type `integer`.
    fn integer(number: i64) -> QtiValue {
        QtiValue(json!({ "base": { "integer": number } }))
    }

    /// platform/marking#One mark computed in two ways
    #[test]
    fn two_marks_within_the_tolerance_give_the_higher_or_the_mean() {
        use Resolution::{Higher, Mean};
        for (resolution, tolerance, marks, score) in [
            (Higher, 0.0, (4.0, 4.0), Some(4.0)),
            (Higher, 1.0, (3.0, 4.0), Some(4.0)),
            (Higher, 1.0, (4.0, 3.0), Some(4.0)),
            (Mean, 1.0, (3.0, 4.0), Some(3.5)),
            (Mean, 1.0, (2.0, 5.0), None),
            (Higher, 0.0, (4.0, 4.5), None),
            // Their difference as floats is more than 0.1.
            (Higher, 0.1, (4.3, 4.4), Some(4.4)),
            (Higher, 0.1, (4.3, 4.41), None),
            // The first is 0.1 added a hundred times.
            (Higher, 0.0, (9.999_999_999_999_98, 10.0), Some(10.0)),
            // Their mean as floats is 3.1500000000000004.
            (Mean, 0.1, (3.1, 3.2), Some(3.15)),
        ] {
            let (one, other) = marks;
            assert_eq!(
                resolved((&float(one), &float(other)), tolerance, resolution),
                score.map(float),
                "{resolution:?} of {marks:?}"
            );
        }
    }

    #[test]
    fn the_mean_of_two_whole_numbers_is_a_score_when_it_is_one() {
        let mean = |one, other| resolved((&integer(one), &integer(other)), 2.0, Resolution::Mean);
        assert_eq!(mean(3, 5), Some(integer(4)));
        assert_eq!(mean(-3, -5), Some(integer(-4)));
        assert_eq!(mean(4, 4), Some(integer(4)));
        assert_eq!(mean(3, 4), None);
        assert_eq!(mean(-1, 0), None);
    }
}
