//! What a learner's launch shows. The kernel starts an attempt for whoever
//! has none open, however many they have completed, so the tool asks a
//! learner who has completed one, and counts those of a link with an attempt
//! limit itself.

use provatia_kernel_client::{
    Attempt, AttemptId, AttemptQuery, AttemptState, CandidateId, CandidateSessionToken, Client,
    Cursor, Delivery, DeliveryId, DeliveryState, EarlierTokens, RequestError, ReviewPolicy,
    StartAttempt,
};
use time::OffsetDateTime;

use crate::binding::Binding;

/// The attempt a launch shows, or asks about, and what it shows.
#[derive(Debug)]
pub(super) struct Admitted {
    pub(super) attempt: AdmittedAttempt,
    pub(super) shown: Shown,
}

/// An attempt as the kernel gave it to a launch.
#[derive(Debug)]
pub(super) struct AdmittedAttempt {
    pub(super) id: AttemptId,
    /// When the kernel started it.
    pub(super) created_at: OffsetDateTime,
    /// Whether it did so for this launch, so that it has no result yet.
    pub(super) is_new: bool,
}

impl AdmittedAttempt {
    /// `attempt`, which the kernel held before the launch.
    fn held(attempt: &Attempt) -> Self {
        Self {
            id: attempt.id.clone(),
            created_at: attempt.created_at,
            is_new: false,
        }
    }
}

/// What a launch shows.
#[derive(Debug)]
pub(super) enum Shown {
    /// The attempt, in the player, which runs it with this new token.
    Player(CandidateSessionToken),
    /// How the learner stands, since the attempt is their latest completed
    /// one, and a further one is theirs to choose, or none is left and the
    /// answers are not shown.
    Standing(Box<Standing>),
}

/// How a learner stands who has completed an attempt and has none open.
#[derive(Debug)]
pub(crate) struct Standing {
    pub(crate) delivery: Delivery,
    /// How many attempts they have completed.
    pub(crate) taken: u32,
    /// How many more the link lets them complete, if it has a limit.
    pub(crate) left: Option<u32>,
}

impl Standing {
    /// Whether they may start another attempt.
    pub(crate) fn may_take_again(&self) -> bool {
        self.delivery.state == DeliveryState::Open && self.left != Some(0)
    }

    /// Whether the delivery shows them the answers of a completed attempt.
    pub(crate) fn shows_answers(&self) -> bool {
        self.delivery.review_policy != ReviewPolicy::None
    }
}

/// What a launch of a link of `binding` shows `candidate`: the open attempt,
/// or their first; and after a completed one another, once they have chosen
/// it, or else how they stand, or, where they may start no other, the latest
/// for review, if the delivery shows it. They chose it by a choice offered
/// after the attempt `chosen_after`: where they have a later one, the choice
/// is used, and shows that one.
///
/// # Errors
///
/// Returns the kernel's refusal of a request, or its failure.
pub(super) async fn admit(
    kernel: &Client,
    binding: &Binding,
    candidate: &CandidateId,
    chosen_after: Option<&AttemptId>,
) -> Result<Admitted, RequestError> {
    let attempts = attempts_of(kernel, &binding.delivery, candidate).await?;
    let taken = u32::try_from(attempts.len()).unwrap_or(u32::MAX);
    // A start would replace an open one by one beyond the limit were it
    // completed meanwhile, as when its time is up.
    let is_open = |attempt: &&Attempt| attempt.state != AttemptState::Completed;
    if let Some(open) = attempts.iter().find(is_open) {
        return show(kernel, open).await;
    }
    if let Some(latest) = attempts.iter().max_by_key(|attempt| attempt.created_at) {
        if chosen_after.is_some_and(|attempt| *attempt != latest.id) {
            return show(kernel, latest).await;
        }
        let limit = binding.attempt_limit;
        let standing = Standing {
            delivery: kernel.get_delivery(&binding.delivery).await?,
            taken,
            left: limit.map(|limit| limit.get().saturating_sub(taken)),
        };
        if !standing.may_take_again() && standing.shows_answers() {
            return show(kernel, latest).await;
        }
        if !(standing.may_take_again() && chosen_after.is_some()) {
            return Ok(Admitted {
                attempt: AdmittedAttempt::held(latest),
                shown: Shown::Standing(Box::new(standing)),
            });
        }
    }
    let started = kernel
        .start_attempt(&binding.delivery, &StartAttempt::of(candidate))
        .await?;
    Ok(Admitted {
        attempt: AdmittedAttempt {
            is_new: true,
            ..AdmittedAttempt::held(&started.attempt)
        },
        shown: Shown::Player(started.candidate_session_token),
    })
}

/// `attempt` in the player.
async fn show(kernel: &Client, attempt: &Attempt) -> Result<Admitted, RequestError> {
    let token = kernel
        .issue_candidate_session_token(&attempt.id, EarlierTokens::Kept)
        .await?;
    Ok(Admitted {
        attempt: AdmittedAttempt::held(attempt),
        shown: Shown::Player(token),
    })
}

/// Every attempt of `candidate` in `delivery`.
async fn attempts_of(
    kernel: &Client,
    delivery: &DeliveryId,
    candidate: &CandidateId,
) -> Result<Vec<Attempt>, RequestError> {
    let mut attempts = Vec::new();
    let mut cursor: Option<Cursor> = None;
    loop {
        let query = AttemptQuery {
            candidate: Some(candidate),
            state: None,
            cursor: cursor.as_ref(),
        };
        let page = kernel.list_attempts(delivery, &query).await?;
        attempts.extend(page.data);
        cursor = page.next_cursor;
        if cursor.is_none() {
            return Ok(attempts);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use axum::http::StatusCode;
    use provatia_kernel_client::{ApiCredential, KernelUrl};
    use provatia_kernel_testing::answer;
    use provatia_lti_tool_testing::served_delivery;
    use provatia_service_testing::StandIn;
    use serde_json::{Value, json};

    use super::*;

    /// What a launch of a link of the attempt limit `limit` shows a learner
    /// whose attempts in its delivery are in `states`, the first started
    /// first, where the delivery is in `state` with the review policy
    /// `policy`, and the learner has chosen a further attempt after
    /// `chosen_after`, if they have; and the paths of the requests sent to
    /// the kernel, below the delivery or the attempts.
    async fn admitted(
        states: &[&str],
        (state, policy): (&str, &str),
        limit: Option<u32>,
        chosen_after: Option<&str>,
    ) -> (Admitted, Vec<String>) {
        let attempts: Vec<Value> = states
            .iter()
            .enumerate()
            .map(|(index, state)| {
                answer(
                    "Attempt",
                    json!({
                        "id": format!("att_{}", index + 1),
                        "candidate": "learner",
                        "state": state,
                        "created_at": format!("2026-12-05T09:1{index}:08.733905Z"),
                    }),
                )
            })
            .collect();
        // One answer to every request, of which each takes what is its own.
        let mut served = served_delivery("dlv_1");
        for (member, value) in [
            ("state", json!(state)),
            ("review_policy", json!(policy)),
            ("data", json!(attempts)),
            ("attempt", json!(attempts.last())),
            ("token", json!("the candidate session token")),
            (
                "candidate_session_token",
                json!({ "token": "the candidate session token" }),
            ),
        ] {
            served[member] = value;
        }
        let kernel = StandIn::start(StatusCode::OK, "application/json", served.to_string()).await;
        let client = Client::new(
            KernelUrl::new(kernel.url().clone()).expect("a base URL"),
            ApiCredential::new(format!(
                "pvk_ten_01m92pkxq2ebc9va3d6mefk9v4_{}",
                "0f".repeat(32)
            ))
            .expect("an API credential"),
        );
        let binding = Binding {
            delivery: DeliveryId::from("dlv_1".to_owned()),
            attempt_limit: limit.and_then(NonZeroU32::new),
        };
        let candidate = CandidateId::from("learner".to_owned());
        let chosen_after = chosen_after.map(|attempt| AttemptId::from(attempt.to_owned()));
        let admitted = admit(&client, &binding, &candidate, chosen_after.as_ref())
            .await
            .expect("the kernel answers");
        let requests = kernel.requests();
        let paths = requests.iter().map(|request| {
            let path = request.split('?').next().unwrap_or_default();
            path.trim_start_matches("/v1/").to_owned()
        });
        (admitted, paths.collect())
    }

    /// The requests with which a launch lists the learner's attempts, reads
    /// the delivery, and shows the attempt `att_2`.
    const ATTEMPTS: &str = "deliveries/dlv_1/attempts";
    const DELIVERY: &str = "deliveries/dlv_1";
    const SHOW_SECOND: &str = "attempts/att_2/candidate-session-tokens";

    /// The kernel may complete an attempt whose time is up after it lists it
    /// as open, and a start would then begin another beyond the limit.
    ///
    /// lti/launches#Relaunch mid-attempt
    #[tokio::test]
    async fn an_attempt_listed_as_open_is_shown_without_a_start() {
        for (limit, chosen_after) in [(Some(1), None), (None, Some("att_1"))] {
            let states = ["completed", "in_progress"];
            let (admitted, requests) =
                admitted(&states, ("open", "none"), limit, chosen_after).await;
            assert_eq!(admitted.attempt.id.as_str(), "att_2");
            assert!(matches!(admitted.shown, Shown::Player(_)));
            assert_eq!(requests, [ATTEMPTS, SHOW_SECOND]);
        }
    }

    /// lti/launches#Attempt limit reached
    /// lti/launches#Assessment closed after an attempt
    #[tokio::test]
    async fn the_latest_attempt_is_shown_where_no_other_may_be_taken_and_its_answers_are() {
        for (state, limit) in [("open", Some(2)), ("open", Some(1)), ("closed", None)] {
            for chosen_after in [None, Some("att_2")] {
                let delivery = (state, "responses");
                let (admitted, requests) =
                    admitted(&["completed"; 2], delivery, limit, chosen_after).await;
                assert_eq!(admitted.attempt.id.as_str(), "att_2");
                assert!(matches!(admitted.shown, Shown::Player(_)));
                assert_eq!(requests, [ATTEMPTS, DELIVERY, SHOW_SECOND], "{state}");
            }
        }
    }

    /// lti/launches#Finished quiz opened again
    /// lti/launches#Nothing left and nothing to see
    /// lti/launches#Assessment closed after an attempt
    #[tokio::test]
    async fn a_learner_who_completed_an_attempt_is_told_how_they_stand_and_none_is_started() {
        for (delivery, limit, chosen_after, expected) in [
            (("open", "responses"), None, None, (true, None)),
            (("open", "none"), Some(3), None, (true, Some(1))),
            (("open", "none"), Some(2), Some("att_2"), (false, Some(0))),
            (("closed", "none"), None, Some("att_2"), (false, None)),
        ] {
            let (admitted, requests) =
                admitted(&["completed"; 2], delivery, limit, chosen_after).await;
            assert_eq!(admitted.attempt.id.as_str(), "att_2");
            let Shown::Standing(standing) = admitted.shown else {
                panic!("{delivery:?} shows an attempt");
            };
            let stands = (standing.may_take_again(), standing.left);
            assert_eq!((standing.taken, stands), (2, expected), "{delivery:?}");
            assert_eq!(requests, [ATTEMPTS, DELIVERY], "{delivery:?}");
        }
    }
}
