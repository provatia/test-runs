//! The recording of a learner's launch: its attempt, the line item its scores
//! go to, and the end of the launch, in one transaction, so that whoever reads
//! an event of the attempt finds one or the other.

use provatia_kernel_client::DeliveryId;
use sqlx::PgPool;

use super::admission::AdmittedAttempt;
use super::choices;
use crate::attempts::{self, LaunchedAttempt};
use crate::database::registration_transaction;
use crate::id::RegistrationId;
use crate::score_publication::queue;
use crate::score_publication::results::ResultRevision;
use crate::starts::{self, Launching};

/// What became of recording a launched attempt.
#[derive(Debug, PartialEq)]
pub(super) enum Recording {
    /// It is recorded.
    Recorded,
    /// It is recorded, with a line item that it had not, or that another
    /// registration had. Its launch goes on until [`end_with_result`], since
    /// the followers may have passed its result over: the event of a result
    /// read before gave the line item no score.
    LineItemAdded,
    /// Nothing is stored, since this many deletions have been read, more than
    /// the launch knew of, and one may be of this attempt.
    DeletionRead(i32),
    /// Nothing is stored, since the launch has been settled as one cut off.
    Settled,
}

/// Records that the learner of `launched` launched `attempt` of `delivery`
/// through the learning platform of `registration_id`. The line item of
/// `launched` joins those of the attempt's earlier launches, and its scores go
/// through this launch's registration and deployment from now on. In the same
/// transaction its launch, `launching`, ends, and `choice`, by which the learner
/// took a further attempt, if they did, starts no other.
///
/// # Errors
///
/// Returns a failure of the database.
pub(super) async fn record(
    pool: &PgPool,
    registration_id: RegistrationId,
    (delivery, attempt): (&DeliveryId, &AdmittedAttempt),
    launched: &LaunchedAttempt,
    launching: Launching,
    choice: Option<&str>,
) -> Result<Recording, sqlx::Error> {
    let mut transaction = registration_transaction(pool, registration_id).await?;
    let started = (&attempt.id, delivery, attempt.created_at);
    attempts::insert(
        &mut transaction,
        registration_id,
        started,
        &launched.subject,
    )
    .await?;
    let is_result_passed_over = match &launched.line_item {
        Some(line_item) => {
            let is_added = attempts::insert_line_item(
                &mut transaction,
                registration_id,
                &attempt.id,
                &launched.deployment_id,
                line_item,
            )
            .await?;
            is_added && !attempt.is_new
        }
        None => false,
    };
    match starts::load_deletions(&mut transaction, launching.start).await? {
        None => return Ok(Recording::Settled),
        Some(read) if read != launching.deletions => return Ok(Recording::DeletionRead(read)),
        Some(_) => {}
    }
    if let Some(choice) = choice {
        choices::update_started(&mut transaction, choice, &attempt.id).await?;
    }
    if !is_result_passed_over {
        starts::end(&mut transaction, launching.start).await?;
    }
    transaction.commit().await?;
    Ok(if is_result_passed_over {
        Recording::LineItemAdded
    } else {
        Recording::Recorded
    })
}

/// Ends `launching`, a launch that added a line item to an attempt, with the
/// score of `result`, the attempt's, if it has one, added to those pending
/// for each line item it was not added for before.
///
/// # Errors
///
/// Returns a failure of the database.
pub(super) async fn end_with_result(
    pool: &PgPool,
    registration_id: RegistrationId,
    launching: Launching,
    result: Option<ResultRevision>,
) -> Result<(), sqlx::Error> {
    let mut transaction = registration_transaction(pool, registration_id).await?;
    if let Some(result) = result {
        queue::lock(&mut transaction, registration_id).await?;
        queue::insert(&mut transaction, registration_id, &[result]).await?;
    }
    starts::end(&mut transaction, launching.start).await?;
    transaction.commit().await
}

#[cfg(test)]
mod tests {
    use super::*;
    use provatia_kernel_client::{AttemptId, CandidateId, EventPosition};
    use provatia_lti_tool_testing::ToolDatabase;
    use provatia_service_testing::wait_for_locks;
    use reqwest::Url;
    use time::OffsetDateTime;

    use super::super::LearnerLaunch;
    use crate::binding::Binding;
    use crate::pages::strings::Locale;
    use crate::registrations::tests::register;
    use crate::score_publication::Unrecorded;

    /// Launches `attempt`, which its learner has completed unless it is new,
    /// through `registration` with `line_item`, by `choice` if one is given.
    async fn launch(
        pool: &PgPool,
        registration: RegistrationId,
        attempt: &AdmittedAttempt,
        line_item: Option<&str>,
        choice: Option<&str>,
    ) -> (Recording, Launching) {
        let launched = launched(line_item);
        let delivery = DeliveryId::from("dlv_1".to_owned());
        let learner = (&delivery, &CandidateId::from("candidate-1".to_owned()));
        let start = starts::insert(pool, registration, learner, &launched)
            .await
            .expect("the launch under way");
        let started = (&delivery, attempt);
        let recording = record(pool, registration, started, &launched, start, choice)
            .await
            .expect("the launched attempt");
        (recording, start)
    }

    fn launched(line_item: Option<&str>) -> LaunchedAttempt {
        let base = Url::parse("https://platform.example/lineitems/").expect("a URL");
        LaunchedAttempt {
            deployment_id: "deployment-1".to_owned(),
            subject: "learner-1".to_owned(),
            line_item: line_item.map(|number| base.join(number).expect("a URL")),
        }
    }

    /// The attempt `id`, started `hour` hours after the first.
    fn attempt(id: &str, hour: i64) -> AdmittedAttempt {
        AdmittedAttempt {
            id: AttemptId::from(id.to_owned()),
            created_at: OffsetDateTime::UNIX_EPOCH + time::Duration::hours(hour),
            is_new: false,
        }
    }

    /// The result of `attempt` in `revision`.
    fn result(attempt: &AdmittedAttempt, revision: u32) -> ResultRevision {
        ResultRevision {
            attempt: attempt.id.clone(),
            revision,
            made_at: OffsetDateTime::UNIX_EPOCH + time::Duration::days(i64::from(revision)),
        }
    }

    /// A learner who has completed the attempt launches it through two links
    /// in turn, and then through another registration, and each score is
    /// published before the next launch.
    ///
    /// lti/score-publication#Completed attempt launched through a new link
    /// lti/score-publication#Launches through two links in turn
    #[tokio::test]
    async fn a_relaunch_adds_the_score_to_each_line_item_once() {
        let database = ToolDatabase::create().await;
        let pool = &database.pool;
        let first = register(pool, "client-1").await;
        let second = register(pool, "client-2").await;
        let attempt = attempt("att_1", 0);
        for (registration, line_item, expected, added) in [
            (first, None, Recording::Recorded, 0),
            (first, Some("1"), Recording::LineItemAdded, 1),
            (first, Some("2"), Recording::LineItemAdded, 1),
            (first, Some("1"), Recording::Recorded, 0),
            (first, None, Recording::Recorded, 0),
            (first, Some("2"), Recording::Recorded, 0),
            (second, Some("2"), Recording::LineItemAdded, 0),
            (second, Some("3"), Recording::LineItemAdded, 1),
        ] {
            let (recording, start) = launch(pool, registration, &attempt, line_item, None).await;
            assert_eq!(recording, expected, "{line_item:?}");
            if recording == Recording::LineItemAdded {
                end_with_result(pool, registration, start, Some(result(&attempt, 1)))
                    .await
                    .expect("the end of the launch");
            }
            let published = sqlx::query("DELETE FROM pending_scores")
                .execute(pool)
                .await
                .expect("the scores are published");
            assert_eq!(published.rows_affected(), added, "{line_item:?}");
        }
        let stored: Vec<(String, i64)> = sqlx::query_as(
            "SELECT line_item, registration_id FROM attempt_line_items ORDER BY line_item",
        )
        .fetch_all(pool)
        .await
        .expect("the line items");
        assert_eq!(
            stored,
            [("1", first), ("2", second), ("3", second)].map(|(number, registration)| (
                format!("https://platform.example/lineitems/{number}"),
                registration.0
            ))
        );
        let under_way: i64 = sqlx::query_scalar("SELECT count(*) FROM launch_starts")
            .fetch_one(pool)
            .await
            .expect("the launches under way");
        assert_eq!(under_way, 0);
    }

    /// The row of the choice is held while its attempt is recorded, as where
    /// the tool is stopped between the two.
    ///
    /// lti/launches#Tool stopped after the attempt was started
    #[tokio::test]
    async fn a_choice_and_the_attempt_it_started_are_recorded_at_once() {
        let database = ToolDatabase::create().await;
        let pool = &database.pool;
        let registration_id = register(pool, "client-1").await;
        let completed = attempt("att_1", 0);
        launch(pool, registration_id, &completed, None, None).await;
        let asked = LearnerLaunch {
            registration_id,
            binding: Binding {
                delivery: DeliveryId::from("dlv_1".to_owned()),
                attempt_limit: None,
            },
            launched: launched(None),
        };
        choices::insert(pool, "choice-1", &asked, &completed.id, Locale::English)
            .await
            .expect("the choice");
        let recorded = async || -> (i64, i64) {
            sqlx::query_as(
                "SELECT (SELECT count(*) FROM attempts WHERE attempt_id = 'att_2'),
                        (SELECT count(*) FROM launch_choices WHERE started_attempt_id = 'att_2')",
            )
            .fetch_one(pool)
            .await
            .expect("what is recorded")
        };

        let mut held = registration_transaction(pool, registration_id)
            .await
            .expect("a transaction");
        sqlx::query("SELECT FROM launch_choices FOR UPDATE")
            .fetch_one(&mut *held)
            .await
            .expect("the choice");
        let further = AdmittedAttempt {
            is_new: true,
            ..attempt("att_2", 1)
        };
        tokio::join!(
            launch(pool, registration_id, &further, None, Some("choice-1")),
            async {
                wait_for_locks(pool, 1).await;
                assert_eq!(recorded().await, (0, 0));
                held.commit().await.expect("the row released");
            }
        );
        assert_eq!(recorded().await, (1, 1));
    }

    /// A launch adds the score of the later attempt to a line item while the
    /// result of the earlier one, rescored, is read: both wait for the row of
    /// the score pending, the launch first.
    ///
    /// lti/score-publication#Earlier attempt rescored after a later one was scored
    #[tokio::test]
    async fn a_launch_and_a_rescoring_at_once_leave_the_score_of_the_later_attempt() {
        let database = ToolDatabase::create().await;
        let pool = &database.pool;
        let registration = register(pool, "client-1").await;
        let [earlier, later] = [attempt("att_a", 0), attempt("att_b", 1)];
        let (recording, start) = launch(pool, registration, &earlier, Some("1"), None).await;
        assert_eq!(recording, Recording::LineItemAdded);
        end_with_result(pool, registration, start, Some(result(&earlier, 1)))
            .await
            .expect("the end of the launch");
        let [read, next] = ["evt_a", "evt_b"].map(|at| EventPosition::from(at.to_owned()));
        let follow = async |after: Option<&EventPosition>, to, results: &[ResultRevision]| {
            let (gone, unrecorded) = (queue::Gone::default(), Unrecorded::default());
            queue::update_position(pool, registration, after, to, results, &gone, &unrecorded)
                .await
                .expect("the position")
        };
        assert!(follow(None, &read, &[]).await);
        let (_, start) = launch(pool, registration, &later, Some("1"), None).await;

        let mut held = registration_transaction(pool, registration)
            .await
            .expect("a transaction");
        sqlx::query("SELECT FROM pending_scores FOR UPDATE")
            .fetch_one(&mut *held)
            .await
            .expect("the score pending");
        let results = [result(&earlier, 2)];
        let (ended, moved, ()) = tokio::join!(
            end_with_result(pool, registration, start, Some(result(&later, 1))),
            async {
                wait_for_locks(pool, 1).await;
                follow(Some(&read), &next, &results).await
            },
            async {
                wait_for_locks(pool, 2).await;
                held.commit().await.expect("the row released");
            }
        );

        ended.expect("the end of the launch");
        assert!(moved);
        let pending: Vec<String> = sqlx::query_scalar("SELECT attempt_id FROM pending_scores")
            .fetch_all(pool)
            .await
            .expect("the scores pending");
        assert_eq!(pending, [later.id.as_str()]);
    }
}
