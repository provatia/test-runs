//! The event log positions and pending scores of score publication.

use std::time::Duration;

use provatia_kernel_client::{AttemptId, EventPosition};
use provatia_lti::random_hex;
use provatia_lti_tool::id::RegistrationId;
use provatia_lti_tool::score_publication::Unrecorded;
use provatia_lti_tool::score_publication::queue::{
    self, PendingScore, RETRIES, ResultRevision, Retry,
};
use provatia_lti_tool_testing::{Installation, SECOND_CLIENT_ID};
use sqlx::PgPool;
use time::OffsetDateTime;

use crate::support::{KERNEL, UNUSED_CREDENTIAL, record_attempt};

/// Longer than any test takes.
const LEASE: Duration = Duration::from_mins(5);

/// The line item the tests' launches declare.
const LINE_ITEM: &str = "https://platform.example/lineitems/7/lineitem";

/// Positions written as the kernel writes them: two that one instance moves
/// to in turn, and one that a second instance, reading from the same
/// position, would move to.
const FIRST: &str = "5k2m9q7v1h3x8c0t4w6r2n8p1d";
const SECOND: &str = "7d3n0r8w2j4y9e1v5x7s3p9q2f";
const OTHER: &str = "2b8h6m4t0c9z3f7k1q5w8r2n6g";

/// The result of `attempt`, made `seconds` after 2026-11-30T09:33:20Z.
fn score_at(attempt: &str, seconds: i64) -> ResultRevision {
    ResultRevision {
        attempt: AttemptId::from(attempt.to_owned()),
        revision: 1,
        made_at: OffsetDateTime::from_unix_timestamp(1_796_000_000 + seconds).expect("a time"),
    }
}

fn score(attempt: &str) -> ResultRevision {
    score_at(attempt, 0)
}

/// The score of `result` as it waits.
fn waiting(result: ResultRevision) -> PendingScore {
    PendingScore {
        attempt: result.attempt,
        occurred_at: result.made_at,
    }
}

fn position(text: &str) -> EventPosition {
    EventPosition::from(text.to_owned())
}

/// Adds `scores` as a read from the position `read` to `next` does, and returns
/// whether it moved the position.
async fn add(
    pool: &PgPool,
    registration: RegistrationId,
    read: Option<&str>,
    next: &str,
    scores: &[ResultRevision],
) -> bool {
    let read = read.map(position);
    queue::update_position(
        pool,
        registration,
        read.as_ref(),
        &position(next),
        scores,
        &[],
        &Unrecorded::default(),
    )
    .await
    .expect("the database answers")
}

/// The attempts of the pending scores, in the order they were added.
async fn pending(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar("SELECT attempt_id FROM pending_scores ORDER BY pending_score_id")
        .fetch_all(pool)
        .await
        .expect("the pending scores")
}

#[tokio::test]
async fn the_position_moves_once_from_the_position_read_and_adds_its_scores_once() {
    let tool = Installation::start(KERNEL).await;
    let registration = tool.register_platform(UNUSED_CREDENTIAL).await;
    let pool = &tool.database.pool;
    record_attempt(pool, "att_a", "learner-1", Some(LINE_ITEM)).await;
    record_attempt(pool, "att_b", "learner-2", Some(LINE_ITEM)).await;
    // Two instances read the same events from the beginning, then from the
    // first position.
    for (read, next, attempt) in [
        (None, position(FIRST), "att_a"),
        (Some(position(FIRST)), position(SECOND), "att_b"),
    ] {
        let first = queue::update_position(
            pool,
            registration,
            read.as_ref(),
            &next,
            &[score(attempt)],
            &[],
            &Unrecorded::default(),
        )
        .await
        .expect("the database answers");
        let second = queue::update_position(
            pool,
            registration,
            read.as_ref(),
            &position(OTHER),
            &[score(attempt)],
            &[],
            &Unrecorded::default(),
        )
        .await
        .expect("the database answers");
        assert_eq!((first, second), (true, false), "{read:?}");
        assert_eq!(
            queue::load_position(pool, registration)
                .await
                .expect("the database answers"),
            Some(next)
        );
    }
    assert_eq!(pending(pool).await, ["att_a", "att_b"]);
}

/// The longest that a launch may carry, which no compression of the database
/// shortens.
///
/// lti/messages#Identifiers of the longest length
#[tokio::test]
async fn the_score_of_the_longest_line_item_and_subject_waits() {
    let tool = Installation::start(KERNEL).await;
    let registration = tool.register_platform(UNUSED_CREDENTIAL).await;
    let pool = &tool.database.pool;
    let random: String = std::iter::repeat_with(random_hex).take(32).collect();
    let line_item = format!("https://platform.example/{}", &random[..2_023]);
    record_attempt(pool, "att_a", &random[..255], Some(&line_item)).await;
    assert!(add(pool, registration, None, FIRST, &[score("att_a")]).await);
    assert_eq!(pending(pool).await, ["att_a"]);
}

/// lti/score-publication#Claim without the score scope
/// lti/score-publication#Link without a line item
#[tokio::test]
async fn an_attempt_without_a_line_item_through_another_platform_or_unlaunched_adds_no_score() {
    let tool = Installation::start(KERNEL).await;
    let registration = tool.register_platform(UNUSED_CREDENTIAL).await;
    let pool = &tool.database.pool;
    record_attempt(pool, "att_a", "learner-1", None).await;
    // A second registration of the issuer on the tenant, through which
    // another learner launched an attempt with a line item. A launch needs a
    // kernel and the player's bundle, which this suite runs without.
    tool.register_platform_again(UNUSED_CREDENTIAL).await;
    sqlx::query(
        "WITH launched AS (
             INSERT INTO attempts (attempt_id, registration_id, subject, created_at)
             SELECT 'att_b', registration_id, 'learner-2', now() FROM registrations WHERE client_id = $1
             RETURNING attempt_id, registration_id
         )
         INSERT INTO attempt_line_items (attempt_id, line_item, registration_id, deployment_id)
         SELECT attempt_id, 'https://platform.example/lineitems/7/lineitem', registration_id,
                'deployment-1'
         FROM launched",
    )
    .bind(SECOND_CLIENT_ID)
    .execute(pool)
    .await
    .expect("the other registration's attempt");
    let moved = add(
        pool,
        registration,
        None,
        FIRST,
        &[score("att_a"), score("att_b"), score("att_unlaunched")],
    )
    .await;
    assert!(moved);
    assert_eq!(pending(pool).await, Vec::<String>::new());
}

/// Both registrations' followers read the event of one result, and between
/// the two reads a launch through the second takes the attempt over.
///
/// lti/score-publication#Attempt taken over between two reads
#[tokio::test]
async fn a_result_read_through_two_registrations_waits_to_be_published_once() {
    let tool = Installation::start(KERNEL).await;
    let first = tool.register_platform(UNUSED_CREDENTIAL).await;
    let pool = &tool.database.pool;
    record_attempt(pool, "att_a", "learner-1", Some(LINE_ITEM)).await;
    let second = tool.register_platform_again(UNUSED_CREDENTIAL).await;
    assert!(add(pool, first, None, FIRST, &[score("att_a")]).await);
    // A launch needs a kernel and the player's bundle, which this suite runs without.
    sqlx::query(
        "UPDATE attempt_line_items
         SET registration_id = (SELECT max(registration_id) FROM registrations)",
    )
    .execute(pool)
    .await
    .expect("the attempt taken over");
    assert!(add(pool, second, None, FIRST, &[score("att_a")]).await);
    assert_eq!(pending(pool).await, ["att_a"]);
}

#[tokio::test]
async fn a_claimed_score_is_claimed_again_only_once_its_claim_has_ended() {
    let tool = Installation::start(KERNEL).await;
    let registration = tool.register_platform(UNUSED_CREDENTIAL).await;
    let pool = &tool.database.pool;
    record_attempt(pool, "att_a", "learner-1", Some(LINE_ITEM)).await;
    record_attempt(pool, "att_b", "learner-2", Some(LINE_ITEM)).await;
    add(
        pool,
        registration,
        None,
        FIRST,
        &[score("att_a"), score("att_b")],
    )
    .await;
    let claim = || queue::update_claim(pool, registration, LEASE);
    let first = claim()
        .await
        .expect("the database answers")
        .expect("a score");
    let second = claim()
        .await
        .expect("the database answers")
        .expect("a score");
    assert_eq!(
        [&first.score, &second.score],
        [&waiting(score("att_a")), &waiting(score("att_b"))]
    );
    assert_eq!(
        (first.line_item.as_str(), first.subject.as_str()),
        (LINE_ITEM, "learner-1")
    );
    assert_eq!(claim().await.expect("the database answers"), None);

    queue::delete(pool, &first)
        .await
        .expect("the database answers");
    // What an instance that stopped while publishing leaves once its claim
    // has ended, 5 minutes on, longer than a test may wait.
    sqlx::query("UPDATE pending_scores SET claimed_until = now() - interval '1 second'")
        .execute(pool)
        .await
        .expect("the claims end");
    let again = claim().await.expect("the database answers");
    assert_eq!(
        again.map(|claimed| claimed.score),
        Some(waiting(score("att_b")))
    );
}

#[tokio::test]
async fn a_later_score_replaces_one_held_back_and_is_claimed_at_once() {
    let tool = Installation::start(KERNEL).await;
    let registration = tool.register_platform(UNUSED_CREDENTIAL).await;
    let pool = &tool.database.pool;
    record_attempt(pool, "att_a", "learner-1", Some(LINE_ITEM)).await;
    add(pool, registration, None, FIRST, &[score("att_a")]).await;
    let held = queue::update_claim(pool, registration, LEASE)
        .await
        .expect("the database answers")
        .expect("a score");
    queue::update_failure(pool, &held, &RETRIES)
        .await
        .expect("the database answers");

    let rescored = score_at("att_a", 60);
    add(pool, registration, Some(FIRST), SECOND, &[rescored]).await;
    let claimed = queue::update_claim(pool, registration, LEASE)
        .await
        .expect("the database answers")
        .map(|claimed| claimed.score);
    assert_eq!(claimed, Some(waiting(score_at("att_a", 60))));
    assert_eq!(pending(pool).await, ["att_a"]);
}

#[tokio::test]
async fn a_score_replaced_while_it_is_published_leaves_the_later_one_to_publish() {
    let tool = Installation::start(KERNEL).await;
    let registration = tool.register_platform(UNUSED_CREDENTIAL).await;
    let pool = &tool.database.pool;
    // Two attempts of one learner through one link share a line item and
    // user, so the later attempt's score replaces the earlier's.
    record_attempt(pool, "att_a", "learner-1", Some(LINE_ITEM)).await;
    record_attempt(pool, "att_b", "learner-1", Some(LINE_ITEM)).await;
    add(pool, registration, None, FIRST, &[score("att_a")]).await;
    let claim = || queue::update_claim(pool, registration, LEASE);
    let published = claim()
        .await
        .expect("the database answers")
        .expect("a score");
    add(
        pool,
        registration,
        Some(FIRST),
        SECOND,
        &[score_at("att_b", 60)],
    )
    .await;
    assert_eq!(
        claim().await.expect("the database answers"),
        None,
        "nothing is sent while a score of the line item and user is"
    );

    assert_eq!(
        queue::update_failure(pool, &published, &RETRIES)
            .await
            .expect("the database answers"),
        Retry::Replaced
    );
    let failures: Vec<i32> = sqlx::query_scalar("SELECT failures FROM pending_scores")
        .fetch_all(pool)
        .await
        .expect("the pending scores");
    assert_eq!(failures, [0], "the earlier score's failure is not counted");
    let later = claim()
        .await
        .expect("the database answers")
        .expect("the later score");
    assert_eq!(later.score, waiting(score_at("att_b", 60)));
}

/// The identifiers sort against the order in which the attempts started, as
/// those of kernel instances whose clocks differ may.
///
/// lti/score-publication#Earlier attempt rescored after a later one was scored
/// lti/score-publication#Both attempts rescored
#[tokio::test]
async fn no_score_of_an_earlier_attempt_follows_that_of_a_later_one() {
    let tool = Installation::start(KERNEL).await;
    let registration = tool.register_platform(UNUSED_CREDENTIAL).await;
    let pool = &tool.database.pool;
    for (attempt, learner) in [
        ("att_b", "learner-1"),
        ("att_a", "learner-1"),
        ("att_d", "learner-2"),
        ("att_c", "learner-2"),
    ] {
        record_attempt(pool, attempt, learner, Some(LINE_ITEM)).await;
    }
    let revised = |attempt: &str, revision: u32, seconds: i64| ResultRevision {
        revision,
        ..score_at(attempt, seconds)
    };
    let (earlier, later) = ("att_b", "att_a");
    let reads: [(&[ResultRevision], &[&str]); 6] = [
        (&[score(earlier)], &[earlier]),
        // While the later attempt has no result, the earlier one's counts.
        (&[revised(earlier, 2, 60)], &[earlier]),
        (&[score_at(later, 120)], &[later]),
        (&[revised(earlier, 3, 180)], &[]),
        (
            &[revised(later, 2, 240), revised(earlier, 4, 300)],
            &[later],
        ),
        // The later attempt's first result, before the earlier one's revision.
        (
            &[score_at("att_c", 360), revised("att_d", 2, 420)],
            &["att_c"],
        ),
    ];
    let mut read: Option<String> = None;
    for (number, (results, published)) in reads.into_iter().enumerate() {
        let next = format!("{number}{}", &FIRST[1..]);
        assert!(add(pool, registration, read.as_deref(), &next, results).await);
        assert_eq!(pending(pool).await, published, "read {number}");
        while let Some(claimed) = queue::update_claim(pool, registration, LEASE)
            .await
            .expect("the database answers")
        {
            queue::delete(pool, &claimed)
                .await
                .expect("the database answers");
        }
        read = Some(next);
    }
}

#[tokio::test]
async fn deleting_a_score_replaced_while_it_was_published_leaves_the_later_one() {
    let tool = Installation::start(KERNEL).await;
    let registration = tool.register_platform(UNUSED_CREDENTIAL).await;
    let pool = &tool.database.pool;
    record_attempt(pool, "att_a", "learner-1", Some(LINE_ITEM)).await;
    add(pool, registration, None, FIRST, &[score("att_a")]).await;
    let claim = || queue::update_claim(pool, registration, LEASE);
    let published = claim()
        .await
        .expect("the database answers")
        .expect("a score");
    add(
        pool,
        registration,
        Some(FIRST),
        SECOND,
        &[score_at("att_a", 60)],
    )
    .await;
    queue::delete(pool, &published)
        .await
        .expect("the database answers");
    let later = claim().await.expect("the database answers");
    assert_eq!(
        later.map(|later| later.score),
        Some(waiting(score_at("att_a", 60)))
    );
}

/// lti/score-publication#Learning platform temporarily unavailable
/// lti/score-publication#Learning platform down for a week
#[tokio::test]
async fn a_failed_score_waits_twice_as_long_each_time_and_is_deleted_after_a_week() {
    let tool = Installation::start(KERNEL).await;
    let registration = tool.register_platform(UNUSED_CREDENTIAL).await;
    let pool = &tool.database.pool;
    record_attempt(pool, "att_a", "learner-1", Some(LINE_ITEM)).await;
    add(pool, registration, None, FIRST, &[score("att_a")]).await;
    // The minutes until the score may be claimed again, rounded, once a
    // claim of it has failed.
    let fail_once = async || {
        // The retry waits a minute at least, longer than a test may.
        sqlx::query("UPDATE pending_scores SET retry_at = '-infinity'")
            .execute(pool)
            .await
            .expect("the hold ends");
        let claimed = queue::update_claim(pool, registration, LEASE)
            .await
            .expect("the database answers")
            .expect("a score");
        let retry = queue::update_failure(pool, &claimed, &RETRIES)
            .await
            .expect("the database answers");
        let held: Option<f64> = sqlx::query_scalar(
            "SELECT round(extract(epoch FROM retry_at - now()) / 60)::float8 FROM pending_scores",
        )
        .fetch_optional(pool)
        .await
        .expect("the hold is read");
        (retry, held)
    };
    let mut holds = Vec::new();
    for _ in 0..8 {
        holds.push(fail_once().await);
    }
    let minutes: Vec<f64> = holds
        .iter()
        .map(|(retry, held)| {
            assert_eq!(*retry, Retry::Scheduled);
            held.expect("the score is held")
        })
        .collect();
    assert_eq!(minutes, [1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 60.0, 60.0]);
    assert_eq!(
        queue::update_claim(pool, registration, LEASE)
            .await
            .expect("the database answers"),
        None,
        "a held score is not claimed"
    );

    // A week of failures is longer than a test may wait.
    sqlx::query("UPDATE pending_scores SET first_failed_at = now() - interval '7 days'")
        .execute(pool)
        .await
        .expect("a week passes");
    assert_eq!(fail_once().await, (Retry::Expired, None));
}

/// lti/personal-data#Candidate erased
#[tokio::test]
async fn an_erased_attempt_is_deleted_with_its_score_and_timestamp_and_other_learners_kept() {
    let tool = Installation::start(KERNEL).await;
    let registration = tool.register_platform(UNUSED_CREDENTIAL).await;
    let pool = &tool.database.pool;
    record_attempt(pool, "att_a", "learner-1", Some(LINE_ITEM)).await;
    record_attempt(pool, "att_b", "learner-2", Some(LINE_ITEM)).await;
    add(
        pool,
        registration,
        None,
        FIRST,
        &[score("att_a"), score("att_b")],
    )
    .await;
    // A score is sent only with a result read from a kernel, which these tests
    // run without.
    sqlx::query("UPDATE attempt_line_items SET sent_at = scored_at")
        .execute(pool)
        .await
        .expect("the timestamps sent");
    let moved = queue::update_position(
        pool,
        registration,
        Some(&position(FIRST)),
        &position(SECOND),
        &[],
        &[AttemptId::from("att_a".to_owned())],
        &Unrecorded::default(),
    )
    .await
    .expect("the database answers");
    assert!(moved);
    let attempts: Vec<String> = sqlx::query_scalar("SELECT attempt_id FROM attempts")
        .fetch_all(pool)
        .await
        .expect("the attempts");
    let timestamps: Vec<String> = sqlx::query_scalar("SELECT attempt_id FROM attempt_line_items")
        .fetch_all(pool)
        .await
        .expect("the line items with their timestamps");
    assert_eq!(
        [attempts, pending(pool).await, timestamps],
        ["att_b", "att_b", "att_b"].map(|left| vec![left.to_owned()])
    );
}
