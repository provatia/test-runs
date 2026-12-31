//! What the event log says of the results of an examination as the database
//! holds them, without a kernel.

use provatia_platform::database::organization_transaction;
use provatia_platform::id::{ExaminationId, OrganizationId};
use provatia_platform::results;
use sqlx::PgPool;

use crate::support::{KERNEL, published_entries, rank_by_scores};

/// The results that the log may say something of, by the last digit of their
/// attempt: 0 it has never named, and 7 never, since it awaits a score; the
/// others it said to be final, and each but 1 holds other outcomes since. A
/// response of 3 awaits a mark again, that of 4 is on its way to the kernel, as
/// is a score from elsewhere of 5; 6 is cancelled.
const RESULTS: [&str; 7] = [
    "UPDATE entry_attempts SET told_digest = outcomes_digest
     WHERE attempt_id NOT LIKE '%0' AND attempt_id NOT LIKE '%7'",
    "UPDATE entry_attempts SET outcomes_digest = '\\x02' WHERE attempt_id NOT LIKE '%1'",
    "INSERT INTO responses (organization_id, response_id, examination_id, entry_id, attempt_id,
                            item_key, item_title, outcomes, scored)
     SELECT organization_id, gen_random_uuid(), examination_id, entry_id, attempt_id, 'ESSAY',
            'Red planet, essay', '{SCORE}', true
     FROM entries WHERE attempt_id LIKE '%3' OR attempt_id LIKE '%4'",
    "UPDATE responses SET state = 'settling', scores_due_at = now() WHERE attempt_id LIKE '%4'",
    "UPDATE entries SET outcomes_due_at = now() WHERE attempt_id LIKE '%5'",
    "UPDATE entry_attempts SET chosen = 'cancelled' WHERE attempt_id LIKE '%6'",
    "UPDATE entry_attempts SET finalized_at = NULL WHERE attempt_id LIKE '%7'",
];

/// Executes `statement`.
async fn run(pool: &PgPool, statement: &'static str) {
    sqlx::query(statement)
        .execute(pool)
        .await
        .expect("the statement runs");
}

/// What the log gains once the results of `examination` may count again: the
/// type of each event, and the last digit of its attempt.
async fn told(
    pool: &PgPool,
    organization: OrganizationId,
    examination: ExaminationId,
) -> Vec<(String, String)> {
    let last: i64 = sqlx::query_scalar("SELECT coalesce(max(sequence), 0) FROM events")
        .fetch_one(pool)
        .await
        .expect("the log");
    let mut transaction = organization_transaction(pool, organization)
        .await
        .expect("a transaction");
    results::resume(&mut transaction, examination)
        .await
        .expect("what waited goes on");
    transaction.commit().await.expect("the events stay");
    sqlx::query_as(
        "SELECT type, right(resource, 1) FROM events WHERE sequence > $1 ORDER BY sequence",
    )
    .bind(last)
    .fetch_all(pool)
    .await
    .expect("the events")
}

#[tokio::test]
async fn the_log_tells_once_of_a_result_that_counts_or_awaits_and_of_none_on_its_way() {
    let (instance, organization, examination, entries) = published_entries(KERNEL, 8).await;
    let pool = &instance.database.pool;
    rank_by_scores(pool, &entries, &[4.0; 8]).await;
    for statement in RESULTS {
        run(pool, statement).await;
    }
    let told = async || told(pool, organization, examination).await;
    let event = |(kind, attempt): (&str, &str)| (kind.to_owned(), attempt.to_owned());
    let (is_final, changed) = ("result.finalized", "result.revised");

    let first = told().await;
    let again = told().await;
    run(pool, "UPDATE entry_attempts SET outcomes_digest = '\\x03'").await;
    run(
        pool,
        "INSERT INTO rescorings (organization_id, rescoring_id, examination_id, content_id, version,
                                 reason, actor, actor_id, kernel_key, asked_at)
         SELECT organization_id, gen_random_uuid(), examination_id, 'itm_1', 2, 'Wrong key', 'staff_member',
                gen_random_uuid(), 'rescoring', now()
         FROM examinations",
    )
    .await;
    let while_rescored = told().await;
    run(pool, "DELETE FROM rescorings").await;
    let once_rescored = told().await;
    run(
        pool,
        "UPDATE examinations SET state = 'closed', cohort_scores = '[{}]'",
    )
    .await;
    let awaiting = told().await;

    assert_eq!(
        first,
        [(is_final, "0"), (changed, "2"), (changed, "3")].map(event)
    );
    assert_eq!(again, []);
    assert_eq!(while_rescored, []);
    let changed = ["0", "1", "2"].map(|attempt| event((changed, attempt)));
    assert_eq!(once_rescored, changed);
    assert_eq!(awaiting, changed);
}
