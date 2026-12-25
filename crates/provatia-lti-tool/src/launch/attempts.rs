//! The attempts learners launched, and the line items their scores go to,
//! until the kernel erases their candidate.

use provatia_kernel_client::AttemptId;
use reqwest::Url;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;

use super::starts::{self, Launching};
use crate::database::registration_transaction;
use crate::id::RegistrationId;
use crate::score_publication::queue::{self, ResultRevision};

/// A launched attempt: its learner and the line item their scores go to.
#[derive(Debug, Clone)]
pub(super) struct LaunchedAttempt {
    /// The deployment of the latest launch.
    pub(super) deployment_id: String,
    /// The learner's subject claim, the user identifier of their scores.
    pub(super) subject: String,
    /// The URL of the line item the latest launch declared, if it declared
    /// one.
    pub(super) line_item: Option<Url>,
}

/// What became of recording a launched attempt.
#[derive(Debug, PartialEq)]
pub(super) enum Insertion {
    /// It is recorded.
    Recorded,
    /// It is recorded, with a line item that it had not, or that another
    /// registration had. Its launch goes on until [`end_with_result`], since
    /// the followers may have passed its result over: the event of a result
    /// read before gave the line item no score.
    LineItemAdded,
    /// Nothing is stored, since this many erasures have been read, more than
    /// the launch knew of, and one may be of this attempt.
    ErasureRead(i32),
    /// Nothing is stored, since the launch has been settled as one cut off.
    Settled,
}

/// Stores that the learner of `launched` launched `attempt`, which the kernel
/// started at `created_at`, through the learning platform of
/// `registration_id`, in place of an earlier launch's registration: two
/// registrations of one issuer on one tenant give a learner the same
/// candidate, and so the same attempt. The line item of
/// `launched` joins those of the attempt's earlier launches, and its scores
/// go through this launch's registration and deployment from now on. The
/// attempt is of the registration's tenant, which the rows record. Its
/// launch, `launching`, ends in the same transaction.
///
/// # Errors
///
/// Returns a failure of the database.
pub(super) async fn insert(
    pool: &PgPool,
    registration_id: RegistrationId,
    (attempt, created_at): (&AttemptId, OffsetDateTime),
    launched: &LaunchedAttempt,
    launching: Launching,
) -> Result<Insertion, sqlx::Error> {
    let mut transaction = registration_transaction(pool, registration_id).await?;
    // One statement, so that no erasure comes between finding the attempt
    // recorded and locking it.
    let is_new: bool = sqlx::query_scalar(
        "WITH recorded AS (SELECT FROM attempts WHERE attempt_id = $1)
         INSERT INTO attempts (attempt_id, registration_id, subject, created_at)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (attempt_id) DO UPDATE SET registration_id = excluded.registration_id
         RETURNING NOT EXISTS (SELECT FROM recorded)",
    )
    .bind(attempt.as_str())
    .bind(registration_id.0)
    .bind(&launched.subject)
    .bind(created_at)
    .fetch_one(&mut *transaction)
    .await?;
    let is_line_item_added = match &launched.line_item {
        Some(line_item) => {
            let is_added = insert_line_item(
                &mut transaction,
                registration_id,
                attempt,
                &launched.deployment_id,
                line_item,
            )
            .await?;
            is_added && !is_new
        }
        None => false,
    };
    match starts::load_erasures(&mut transaction, launching.start).await? {
        None => return Ok(Insertion::Settled),
        Some(read) if read != launching.erasures => return Ok(Insertion::ErasureRead(read)),
        Some(_) => {}
    }
    if !is_line_item_added {
        starts::end(&mut transaction, launching.start).await?;
    }
    transaction.commit().await?;
    Ok(if is_line_item_added {
        Insertion::LineItemAdded
    } else {
        Insertion::Recorded
    })
}

/// Records that the scores of `attempt` go to `line_item` too, from now on
/// through `deployment_id` of the learning platform of `registration_id`, for
/// which `connection` acts. Returns whether they did not go there through
/// it before.
///
/// # Errors
///
/// Returns a failure of the database.
async fn insert_line_item(
    connection: &mut PgConnection,
    registration_id: RegistrationId,
    attempt: &AttemptId,
    deployment_id: &str,
    line_item: &Url,
) -> Result<bool, sqlx::Error> {
    let recorded_through: Option<i64> = sqlx::query_scalar(
        "WITH recorded AS (
             SELECT registration_id FROM attempt_line_items WHERE attempt_id = $1 AND line_item = $2
         )
         INSERT INTO attempt_line_items (attempt_id, line_item, registration_id, deployment_id)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (attempt_id, line_item) DO UPDATE
         SET registration_id = excluded.registration_id, deployment_id = excluded.deployment_id
         RETURNING (SELECT registration_id FROM recorded)",
    )
    .bind(attempt.as_str())
    .bind(line_item.as_str())
    .bind(registration_id.0)
    .bind(deployment_id)
    .fetch_one(connection)
    .await?;
    Ok(recorded_through != Some(registration_id.0))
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

/// The attempts launched last through the learning platform of
/// `registration_id`, and those with a line item whose scores go through it.
///
/// # Errors
///
/// Returns a failure of the database.
pub(crate) async fn list(
    pool: &PgPool,
    registration_id: RegistrationId,
) -> Result<Vec<AttemptId>, sqlx::Error> {
    let mut transaction = registration_transaction(pool, registration_id).await?;
    let launched: Vec<String> = sqlx::query_scalar(
        "SELECT attempt_id FROM attempts WHERE registration_id = $1
         UNION SELECT attempt_id FROM attempt_line_items WHERE registration_id = $1",
    )
    .bind(registration_id.0)
    .fetch_all(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(launched.into_iter().map(AttemptId::from).collect())
}

/// Deletes `erased`, attempts whose candidate the kernel erased, with the
/// subject claims of their learners, their waiting scores, and their line
/// items, through `connection`, which acts for a
/// registration of their tenant.
///
/// # Errors
///
/// Returns a failure of the database.
pub(crate) async fn delete(
    connection: &mut PgConnection,
    erased: &[AttemptId],
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM attempts WHERE attempt_id = ANY($1)")
        .bind(erased.iter().map(AttemptId::as_str).collect::<Vec<_>>())
        .execute(connection)
        .await
        .map(drop)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use provatia_kernel_client::{ApiCredential, CandidateId, DeliveryId, EventPosition};
    use provatia_lti::Platform;
    use provatia_lti_tool_testing::{ToolDatabase, secret_keys};
    use provatia_service_testing::wait_for_locks;

    use crate::registrations::{self, Registration};
    use crate::score_publication::Unrecorded;

    /// Registers the issuer `https://platform.example` with the client
    /// identifier `client_id`.
    pub(in crate::launch) async fn register(pool: &PgPool, client_id: &str) -> RegistrationId {
        let url =
            |path: &str| Url::parse(&format!("https://platform.example/{path}")).expect("a URL");
        let registration = Registration {
            platform: Platform {
                issuer: "https://platform.example".to_owned(),
                client_id: client_id.to_owned(),
                deployment_ids: vec!["deployment-1".to_owned()],
                key_set_url: url("jwks"),
                authorization_url: url("authorize"),
                token_url: url("token"),
                token_audience: None,
            },
            api_credential: ApiCredential::new(
                "pvk_ten_01m92pkxq2ebc9va3d6mefk9v4_0000000000000000000000000000000000000000000000000000000000000000".to_owned(),
            )
            .expect("an API credential"),
        };
        registrations::insert(pool, &secret_keys(), &registration)
            .await
            .expect("a registration")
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
        let attempt = AttemptId::from("att_01m92qk88xekcvsskd1yrmwf1d".to_owned());
        for (registration, line_item, insertion, added) in [
            (first, None, Insertion::Recorded, 0),
            (first, Some("lineitems/1"), Insertion::LineItemAdded, 1),
            (first, Some("lineitems/2"), Insertion::LineItemAdded, 1),
            (first, Some("lineitems/1"), Insertion::Recorded, 0),
            (first, None, Insertion::Recorded, 0),
            (first, Some("lineitems/2"), Insertion::Recorded, 0),
            (second, Some("lineitems/2"), Insertion::LineItemAdded, 0),
            (second, Some("lineitems/3"), Insertion::LineItemAdded, 1),
        ] {
            let launched = LaunchedAttempt {
                deployment_id: "deployment-1".to_owned(),
                subject: "learner-1".to_owned(),
                line_item: line_item.map(|path| {
                    Url::parse("https://platform.example/")
                        .and_then(|base| base.join(path))
                        .expect("a URL")
                }),
            };
            let learner = (
                &DeliveryId::from("dlv_01m92q79rwft48nwwxbdjt2j29".to_owned()),
                &CandidateId::from("candidate-1".to_owned()),
            );
            let start = starts::insert(pool, registration, learner, &launched)
                .await
                .expect("the launch under way");
            let started = (&attempt, OffsetDateTime::UNIX_EPOCH);
            let inserted = insert(pool, registration, started, &launched, start)
                .await
                .expect("the launched attempt");
            assert_eq!(inserted, insertion, "{line_item:?}");
            if inserted == Insertion::LineItemAdded {
                let result = ResultRevision {
                    attempt: attempt.clone(),
                    revision: 1,
                    made_at: OffsetDateTime::UNIX_EPOCH,
                };
                end_with_result(pool, registration, start, Some(result))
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
        let [earlier, later] =
            ["att_a", "att_b"].map(|attempt| AttemptId::from(attempt.to_owned()));
        let learner = (
            &DeliveryId::from("dlv_01m92q79rwft48nwwxbdjt2j29".to_owned()),
            &CandidateId::from("candidate-1".to_owned()),
        );
        // Launched before through a link without a line item.
        let launch = async |attempt: &AttemptId, hour: i64| {
            let created_at = OffsetDateTime::UNIX_EPOCH + time::Duration::hours(hour);
            let mut under_way = None;
            for (line_item, insertion) in [
                (None, Insertion::Recorded),
                (
                    Some("https://platform.example/lineitems/1"),
                    Insertion::LineItemAdded,
                ),
            ] {
                let launched = LaunchedAttempt {
                    deployment_id: "deployment-1".to_owned(),
                    subject: "learner-1".to_owned(),
                    line_item: line_item.map(|url| Url::parse(url).expect("a URL")),
                };
                let start = starts::insert(pool, registration, learner, &launched)
                    .await
                    .expect("the launch under way");
                let inserted = insert(pool, registration, (attempt, created_at), &launched, start)
                    .await
                    .expect("the launched attempt");
                assert_eq!(inserted, insertion);
                under_way = Some(start);
            }
            under_way.expect("a launch")
        };
        let result = |attempt: &AttemptId, revision: u32| ResultRevision {
            attempt: attempt.clone(),
            revision,
            made_at: OffsetDateTime::UNIX_EPOCH + time::Duration::days(i64::from(revision)),
        };
        let start = launch(&earlier, 0).await;
        end_with_result(pool, registration, start, Some(result(&earlier, 1)))
            .await
            .expect("the end of the launch");
        let [read, next] = ["evt_a", "evt_b"].map(|at| EventPosition::from(at.to_owned()));
        let follow = async |after: Option<&EventPosition>, to, results: &[ResultRevision]| {
            let unrecorded = Unrecorded::default();
            queue::update_position(pool, registration, after, to, results, &[], &unrecorded)
                .await
                .expect("the position")
        };
        assert!(follow(None, &read, &[]).await);
        let start = launch(&later, 1).await;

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
        assert_eq!(pending, [later.as_str()]);
    }
}
