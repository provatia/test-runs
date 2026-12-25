//! Which attempt a learner's launch shows. The kernel gives the open one or
//! starts one, however many the learner has completed, so the tool counts
//! those of a link with an attempt limit itself.

use std::num::NonZeroU32;

use provatia_kernel_client::{
    Attempt, AttemptId, AttemptQuery, AttemptState, CandidateId, CandidateSessionToken, Client,
    Cursor, DeliveryId, EarlierTokens, RequestError, StartAttempt,
};
use time::OffsetDateTime;

/// The attempt a launch shows, and a new candidate session token for it.
#[derive(Debug)]
pub(super) struct Admitted {
    pub(super) attempt: AttemptId,
    /// When the kernel started it.
    pub(super) created_at: OffsetDateTime,
    /// The candidate session token the player runs it with.
    pub(super) token: CandidateSessionToken,
}

/// The attempt of `candidate` in `delivery` that a launch shows: of a link
/// with an attempt limit, the one [`attempt_to_show`] finds; and otherwise
/// the one the kernel gives at a start, which is the open one, where there is
/// one, or a new one.
///
/// # Errors
///
/// Returns the kernel's refusal of a request, or its failure.
pub(super) async fn admit(
    kernel: &Client,
    delivery: &DeliveryId,
    candidate: &CandidateId,
    attempt_limit: Option<NonZeroU32>,
) -> Result<Admitted, RequestError> {
    if let Some(limit) = attempt_limit
        && let Some(attempt) = attempt_to_show(kernel, delivery, candidate, limit).await?
    {
        let token = kernel
            .issue_candidate_session_token(&attempt.id, EarlierTokens::Kept)
            .await?;
        return Ok(Admitted {
            attempt: attempt.id,
            created_at: attempt.created_at,
            token,
        });
    }
    let started = kernel
        .start_attempt(delivery, &StartAttempt::of(candidate))
        .await?;
    Ok(Admitted {
        attempt: started.attempt.id,
        created_at: started.attempt.created_at,
        token: started.candidate_session_token,
    })
}

/// The attempt of `candidate` in `delivery` that is open, which a start would
/// replace by one beyond `limit` were it completed meanwhile, as when its
/// time is up; or the latest completed one, for review, if as many as `limit`
/// are completed.
async fn attempt_to_show(
    kernel: &Client,
    delivery: &DeliveryId,
    candidate: &CandidateId,
    limit: NonZeroU32,
) -> Result<Option<Attempt>, RequestError> {
    let mut completed = Vec::new();
    let mut cursor: Option<Cursor> = None;
    loop {
        let query = AttemptQuery {
            candidate: Some(candidate),
            state: None,
            cursor: cursor.as_ref(),
        };
        let page = kernel.list_attempts(delivery, &query).await?;
        for attempt in page.data {
            if attempt.state != AttemptState::Completed {
                return Ok(Some(attempt));
            }
            completed.push(attempt);
        }
        cursor = page.next_cursor;
        if cursor.is_none() {
            break;
        }
    }
    if u32::try_from(completed.len()).is_ok_and(|count| count < limit.get()) {
        return Ok(None);
    }
    Ok(completed
        .into_iter()
        .max_by_key(|attempt| attempt.created_at))
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use provatia_kernel_client::{ApiCredential, KernelUrl};
    use provatia_service_testing::StandIn;
    use serde_json::json;

    use super::*;

    /// The kernel may complete an attempt whose time is up after it lists it
    /// as open, and a start would then begin another beyond the limit.
    /// lti/launches#Relaunch mid-attempt
    #[tokio::test]
    async fn an_attempt_listed_as_open_within_a_limit_is_shown_without_a_start() {
        let open = "att_01m92qk88xekcvsskd1yrmwf1d";
        let kernel = StandIn::start(
            StatusCode::OK,
            "application/json",
            json!({
                "data": [{
                    "id": open,
                    "candidate": "learner",
                    "state": "in_progress",
                    "created_at": "2026-12-05T09:12:08.733905Z",
                    "items_presented": 1,
                    "items_responded": 0,
                    "remaining_times": [{ "identifier": "planets", "seconds": 0.0 }],
                }],
                "token": "the candidate session token",
            })
            .to_string(),
        )
        .await;
        let client = Client::new(
            KernelUrl::new(kernel.url().clone()).expect("a base URL"),
            ApiCredential::new(format!(
                "pvk_ten_01m92pkxq2ebc9va3d6mefk9v4_{}",
                "0f".repeat(32)
            ))
            .expect("an API credential"),
        );
        let admitted = admit(
            &client,
            &DeliveryId::from("dlv_01m92q79rwft48nwwxbdjt2j29".to_owned()),
            &CandidateId::from("learner".to_owned()),
            NonZeroU32::new(1),
        )
        .await
        .expect("the kernel answers");
        assert_eq!(admitted.attempt.as_str(), open);
        assert_eq!(
            kernel.requests().last(),
            Some(&format!("/v1/attempts/{open}/candidate-session-tokens"))
        );
    }
}
