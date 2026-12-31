//! What its marks and its corrections give a response: another mark to await,
//! adjudication, or a score for each outcome, which the kernel takes.
//!
//! The marks and the corrections are stored before the kernel is told, and
//! the response is [`Settling`](ResponseState::Settling) until the kernel
//! holds the scores they give: the request that gave the last one sends them
//! at once, and the queue's worker what such a request left, as when the
//! kernel was gone. Nothing changes them meanwhile, since a response takes no
//! mark, no change of one, and no correction while it is settling. A rescoring
//! that narrows the range of an outcome has the kernel refuse a score, or let
//! go one it held, which is then sent again to learn why. The marks and the
//! corrections that gave the score are kept with why, and count as none; the
//! response awaits a first mark. Until it is given one, they are sent once more
//! whenever a rescoring puts another version in place. A correction alone counts
//! as none where the kernel still holds the score that it was to replace.

use provatia_api::EntityTag;
use provatia_kernel_client::{
    AttemptResult, Client, ContentDescription, ProblemCode, QtiValue, RequestError, ScoredItem,
    SuppliedScore,
};
use provatia_qti::decimal;
use provatia_service::log;
use serde_json::json;
use sqlx::PgConnection;
use time::OffsetDateTime;

use super::corrections::{self, Correction};
use super::marks::{self, Mark};
use super::outcome_values::{OutcomeValues, within_ranges};
use super::settings::{MarkingSettings, Resolution};
use super::{HeldResponse, ResponseState};
use crate::cohort_scoring::standing_scale;
use crate::decimals::settled;
use crate::examinations::entries::{self, ReadOutcomes};
use crate::examinations::{self, HeldBack};
use crate::id::{CorrectionId, MarkId, OrganizationId, ResponseToMarkId};
use crate::kernel::{Tenant, TenantError, if_held, supply_scores};
use crate::queue::Kind;
use crate::records::event_type::EventType;
use crate::records::{self, Actor};
use crate::results;
use crate::state::ApiState;

/// Where a response stands that `marks`, those that count, in the order they
/// were given, mark under `settings`, once one of them is new: its scores are
/// sent, where they give each outcome one within the range that `described`
/// declares, or it awaits another marker.
pub(super) fn state_by(
    settings: MarkingSettings,
    marks: &[Mark],
    described: &ContentDescription,
) -> ResponseState {
    match scores(settings, marks) {
        // A mark given before a rescoring may lie outside the range since.
        Some(scores) if within_ranges(described, &scores) => ResponseState::Settling,
        _ => ResponseState::awaiting(marks.len()),
    }
}

/// The score that `marks`, those of a response that count, in the order they
/// were given, give each outcome under `settings`, or `None` while they give
/// none.
fn scores(settings: MarkingSettings, marks: &[Mark]) -> Option<OutcomeValues> {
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

/// Those of `marks`, the marks of a settled response that count, in the order
/// they were given, that a score of it rests on under `settings`: the last
/// alone, as a third is, but both of two for their mean, and for the higher
/// each that gives an outcome its score.
pub(super) fn marks_behind(
    settings: MarkingSettings,
    mut marks: Vec<Mark>,
) -> impl Iterator<Item = Mark> {
    match settings {
        MarkingSettings::TwoMarkers { resolution, .. } if marks.len() == 2 => {
            let scores = scores(settings, &marks).unwrap_or_default();
            let points = |value: &QtiValue| value.number().map(settled);
            marks.retain(|mark| {
                let mut values = mark.values.iter();
                resolution == Resolution::Mean
                    || values.any(|(outcome, value)| {
                        let score = scores.get(outcome);
                        score.is_some_and(|score| points(score) == points(value))
                    })
            });
        }
        _ => {
            marks.drain(..marks.len().saturating_sub(1));
        }
    }
    marks.into_iter()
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

/// Why the kernel refused the scores of a response.
#[derive(Debug)]
pub(crate) struct Refusal {
    /// What it says of them.
    pub(crate) why: String,
    /// The version of the item whose range they lie outside, where another
    /// may have them count again.
    pub(crate) version: Option<i64>,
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
            marks: marks::list_counted(transaction, &[response]).await?,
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

    /// Has each of the marks and the corrections count no more, whose scores
    /// the kernel refused as `refusal` says.
    async fn update_refusal(
        &self,
        transaction: &mut PgConnection,
        refusal: &Refusal,
    ) -> Result<(), sqlx::Error> {
        let marks: Vec<MarkId> = self.marks.iter().map(|mark| mark.id).collect();
        marks::update_refusal(&mut *transaction, &marks, refusal).await?;
        let corrections: Vec<CorrectionId> = self.corrections.iter().map(|one| one.id).collect();
        corrections::update_refusal(transaction, &corrections, refusal).await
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
pub(crate) async fn send_due(tenant: &Tenant) -> Result<(), TenantError> {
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
/// correction. Where the kernel refuses them, nothing that the response was
/// given counts any more, and it awaits a first mark; but where it refuses a
/// correction and holds the score before, the correction alone counts no more,
/// unless a rescoring goes on, which may yet widen the range: it is sent again.
///
/// # Errors
///
/// Returns the failure of the database, or of a request to the kernel.
///
/// # Panics
///
/// Never: a settling response has a mark that counts.
pub async fn send(tenant: &Tenant, response: &ResponseToMarkId) -> Result<(), TenantError> {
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
    let was_held_back = examination.held_back;
    let scores = given.scores(examination.settings.marking);
    let mark = given.marks.last().expect("a settling response is marked");
    let why = given.corrections.last().map(|given| given.reason.as_str());
    let (result, refusal) = supply(client, &held, &scores, why).await?;
    let awaits = match (&refusal, &result) {
        (Some(_), Some(result)) => {
            super::awaits(super::item_of(result, &held.key)?, &held.outcomes)
        }
        _ => false,
    };
    let mut transaction = tenant.begin().await?;
    let Some(examination) = examinations::lock_shared(&mut transaction, held.examination).await?
    else {
        return Ok(());
    };
    entries::lock_each(&mut transaction, &[held.entry]).await?;
    if super::lock(&mut transaction, held.id).await?.as_ref() != Some(&held) {
        return Ok(());
    }
    let is_rescored = [was_held_back, examination.held_back].contains(&Some(HeldBack::Rescoring));
    let mut state = ResponseState::Settled;
    let mut event = None;
    match (given.corrections.last(), refusal) {
        (None, None) => {
            let settled = held.event(EventType::ResponseSettled, state);
            event = Some((Actor::from_staff(mark.marked_by), settled));
        }
        (Some(correction), None) => {
            let corrected = held.event(EventType::ScoreCorrected, state);
            event = Some((Actor::from_staff(correction.corrected_by), corrected));
        }
        (Some(_), Some(_)) if !awaits && is_rescored => state = ResponseState::Settling,
        (Some(correction), Some(refusal)) if !awaits => {
            // It never gave the score, and no version has it do so.
            let refusal = Refusal {
                version: None,
                ..refusal
            };
            corrections::update_refusal(&mut transaction, &[correction.id], &refusal).await?;
        }
        (_, Some(refusal)) => {
            given.update_refusal(&mut transaction, &refusal).await?;
            if awaits {
                super::update_let_go(&mut transaction, &[held.id]).await?;
            }
            state = ResponseState::AwaitingFirst;
            let reopened = held.event(EventType::ResponseReopened, state);
            event = Some((Actor::AssessmentPlatform, reopened));
        }
    }
    super::update_state(&mut transaction, held.id, state).await?;
    let read = result.as_ref().map(ReadOutcomes::from);
    entries::update_outcomes(&mut transaction, read.as_ref().as_slice()).await?;
    if !examination.settings.cohort_scores.is_empty() {
        standing_scale::make_due_of(&mut transaction, &[(held.examination, held.entry)]).await?;
    }
    if let Some((actor, event)) = event {
        records::write(&mut transaction, tenant.organization, actor, &[], &[event]).await?;
    }
    // Of scores that it held already, the kernel makes no revision that the
    // follower would hear of.
    results::propagate(&mut transaction, &[(held.examination, held.entry)]).await?;
    transaction.commit().await?;
    Ok(())
}

/// Has the kernel take each of `scores`, those of `response`, which is
/// settling, that its result does not hold, with the response's identifier as
/// their scorer identifier, and `why` they were corrected, where they were, by
/// which its revisions tell a correction from a mark. Returns the result as the
/// kernel then holds it, `None` of an attempt erased there since, and why it
/// refuses the scores, if it does.
///
/// # Errors
///
/// Returns the failure of a request to the kernel.
async fn supply(
    client: &Client,
    response: &HeldResponse,
    scores: &OutcomeValues,
    why: Option<&str>,
) -> Result<(Option<AttemptResult<Vec<ScoredItem>>>, Option<Refusal>), RequestError> {
    let Some(result) = if_held(client.get_result_scores(&response.attempt).await)? else {
        return Ok((None, None));
    };
    let item = super::item_of(&result, &response.key)?;
    let is_held = |outcome: &str, score: &QtiValue| {
        (item.outcomes.iter())
            .find(|(identifier, _)| identifier.as_str() == outcome)
            .is_some_and(|(identifier, held)| {
                held.number() == score.number() && !item.awaiting_scores.contains(identifier)
            })
    };
    let missing: Vec<SuppliedScore> = scores
        .iter()
        .filter(|(outcome, score)| !is_held(outcome, score))
        .map(|(outcome, value)| SuppliedScore {
            key: Some(response.key.clone()),
            outcome: outcome.clone().into(),
            value: value.clone(),
        })
        .collect();
    // One key for as long as the response is settling, so that one of the
    // request and the queue that is late takes back no later correction, and
    // another whenever it is so again: to a key it has seen, the kernel
    // answers as it did before a rescoring let the score go.
    let identifier = response.id.to_string();
    let cause = format!("{identifier} {:?}", response.scores_due_at);
    let (attempt, by) = (&response.attempt, (identifier.as_str(), why));
    match supply_scores(client, attempt, cause.as_bytes(), by, &missing, None).await {
        Err(RequestError::Problem(problem)) if problem.code == ProblemCode::InvalidRequest => {
            let faults: Vec<String> = problem.errors.into_iter().map(|one| one.detail).collect();
            let refusal = Refusal {
                why: faults.join("; "),
                version: Some(item.scored_version.into()),
            };
            // A rescoring may have let go what was held before.
            let result = if_held(client.get_result_scores(attempt).await)?;
            Ok((result, Some(refusal)))
        }
        // It takes none where it holds them all.
        supplied => Ok((supplied?.or(Some(result)), None)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::StaffMemberId;
    use crate::records::StaffActor;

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
    fn the_higher_of_two_marks_rests_on_both_where_they_differ_beyond_8_decimals() {
        let settings = MarkingSettings::TwoMarkers {
            tolerance: 1.0,
            resolution: Resolution::Higher,
        };
        let mark = |score| Mark {
            id: MarkId::generate(),
            response: ResponseToMarkId::generate(),
            marked_by: StaffActor::StaffMember(StaffMemberId::generate()),
            values: OutcomeValues::from([("SCORE".to_owned(), float(score))]),
            comment: None,
            comment_shown: true,
            marked_at: OffsetDateTime::UNIX_EPOCH,
            replaced_at: None,
            refusal: None,
        };
        // The first is 0.1 added a hundred times.
        for (scores, behind) in [([9.999_999_999_999_98, 10.0], 2), ([9.999_999, 10.0], 1)] {
            let marks = scores.map(mark).to_vec();
            assert_eq!(marks_behind(settings, marks).count(), behind, "{scores:?}");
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
