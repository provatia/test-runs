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

use provatia_api::fingerprint;
use provatia_kernel_client::{
    Client, OutcomeScore, ProblemCode, QtiValue, RequestError, SupplyScores,
};
use provatia_service::log;
use serde_json::json;
use sqlx::PgConnection;
use time::OffsetDateTime;

use super::corrections::{self, Correction};
use super::marks::{self, Mark, OutcomeValues};
use super::settings::MarkingSettings;
use super::{HeldResponse, ResponseState};
use crate::cohort_scoring;
use crate::examinations;
use crate::id::{OrganizationId, ResponseToMarkId};
use crate::kernel::{SCORES_A_REQUEST, Tenant, TenantError};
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
                let score = resolution.resolve(tolerance, value, second.values.get(outcome)?)?;
                Some((outcome.clone(), score))
            })
            .collect(),
        (_, marks) => marks.last().map(|mark| mark.values.clone()),
    }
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
            (ResponseState::Settled, Some(event), mark.marker)
        }
        (Some(correction), None) => {
            let event = held.event(EventType::ScoreCorrected, ResponseState::Settled);
            (ResponseState::Settled, Some(event), correction.corrector)
        }
        (None, Some(why)) => {
            marks::update_refusal(&mut transaction, mark.id, &why).await?;
            let state = ResponseState::awaiting(given.marks.len() - 1);
            (state, held.sent_to_adjudication(state), mark.marker)
        }
        (Some(correction), Some(why)) => {
            corrections::update_refusal(&mut transaction, correction.id, &why).await?;
            (ResponseState::Settled, None, correction.corrector)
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
    let (_, item) = match super::scored_item(client, response).await {
        Err(error) if error.is_refused_with(&ProblemCode::NotFound) => return Ok(()),
        read => read?,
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
    let identifier = response.id.to_string();
    for scores in missing.chunks(SCORES_A_REQUEST) {
        let supplied = SupplyScores {
            scorer: &identifier,
            explanation: None,
            scores,
        };
        // The request and the queue, at once, add one revision by one key, and
        // one of them that is late takes back no correction.
        let written = serde_json::to_vec(&supplied).expect("scores are written as JSON");
        let digest = fingerprint("scores", &[last.as_bytes(), &written]);
        let key = format!("marks-{}", base16ct::lower::encode_string(&digest));
        client
            .supply_external_scores(&response.attempt, &supplied, &key)
            .await?;
    }
    Ok(())
}
