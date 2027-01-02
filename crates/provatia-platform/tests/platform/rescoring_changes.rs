//! What a rescoring changed, compared with what stood when it was asked for,
//! in examinations whose results are stored without a kernel.

use provatia_kernel_client::AttemptId;
use provatia_platform::access::Role;
use provatia_platform::cohort_scoring;
use provatia_platform::database::organization_transaction;
use provatia_platform::id::{CandidateRecordId, EntryId, ExaminationId, ItemId, OrganizationId};
use provatia_platform::marking::{self, NewResponse};
use provatia_platform::records::Actor;
use provatia_platform::results::rescorings::{self, Replacement};
use provatia_platform::results::{self, ranks, rescoring_changes};
use reqwest::StatusCode;
use serde_json::json;
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::entry_states::make_up;
use crate::instance::{Instance, PlatformDatabase};
use crate::support::{KERNEL, published_on, rank_by_scores};

/// A closed examination that ranks its entries, 2027-0042 and on, by their
/// scores, which a rescoring changes.
pub(crate) struct Ranked {
    pub(crate) instance: Instance,
    organization: OrganizationId,
    pub(crate) examination: ExaminationId,
    pub(crate) entries: Vec<EntryId>,
}

/// A row of the changes: the candidate's reference, the score before and
/// after, and the rank before and after.
type Change = (String, Option<f64>, Option<f64>, Option<i32>, Option<i32>);

impl Ranked {
    /// The examination, whose four entries have `scores`, ranked.
    async fn with(scores: [f64; 4]) -> Self {
        Self::on(Instance::start(KERNEL).await, &scores).await
    }

    /// The examination on `instance`, with an entry for each of `scores`.
    pub(crate) async fn on(instance: Instance, scores: &[f64]) -> Self {
        let (instance, organization, examination, entries) =
            published_on(instance, scores.len()).await;
        rank_by_scores(&instance.database.pool, &entries, scores).await;
        let ranked = Self {
            instance,
            organization,
            examination,
            entries: entries.into_iter().map(|(entry, _)| entry).collect(),
        };
        ranked.run("UPDATE examinations SET state = 'closed'").await;
        ranked.rank().await;
        ranked
    }

    pub(crate) fn pool(&self) -> &PgPool {
        &self.instance.database.pool
    }

    pub(crate) async fn run(&self, statement: &'static str) {
        sqlx::query(statement)
            .execute(self.pool())
            .await
            .expect("the statement runs");
    }

    /// Gives the result of the entry at `position` the score `score`, or, with
    /// none, stops its processing, as a rescoring may.
    pub(crate) async fn score(&self, position: usize, score: Option<f64>) {
        sqlx::query(
            "UPDATE entry_attempts
             SET numeric_outcomes = jsonb_strip_nulls(jsonb_build_object('SCORE', $2)),
                 finalized_at = CASE WHEN $2 IS NOT NULL THEN now() END,
                 processing_stopped = $2 IS NULL
             WHERE entry_id = $1",
        )
        .bind(self.entries[position].uuid())
        .bind(score)
        .execute(self.pool())
        .await
        .expect("the score is given");
    }

    /// A session of an administrator of the organisation.
    pub(crate) async fn administrator(&self) -> String {
        let roles = [Role::Administrator];
        self.instance
            .staff_session(self.organization, "ani@example.org", &roles)
            .await
    }

    /// Erases the candidate of the entry at `position`, as the administrator of
    /// `session`.
    pub(crate) async fn erase(&self, session: &str, position: usize) {
        let record: Uuid =
            sqlx::query_scalar("SELECT candidate_record_id FROM entries WHERE entry_id = $1")
                .bind(self.entries[position].uuid())
                .fetch_one(self.pool())
                .await
                .expect("the candidate record");
        let path = format!("/v1/candidate-records/{}", CandidateRecordId::from(record));
        let erased = self.instance.delete(&path, session).await;
        assert_eq!(erased.status(), StatusCode::ACCEPTED, "{}", erased.text());
    }

    /// Computes the ranks as the results stand.
    pub(crate) async fn rank(&self) {
        let mut transaction = organization_transaction(self.pool(), self.organization)
            .await
            .expect("a transaction");
        ranks::make_due(&mut transaction, &[self.examination])
            .await
            .expect("the ranks are due");
        transaction.commit().await.expect("they stay due");
        let later = OffsetDateTime::now_utc() + time::Duration::MINUTE;
        ranks::compute_due(self.pool(), self.organization, later)
            .await
            .expect("the ranks are computed");
    }

    /// Asks for the rescoring `number`, with version 2 of an item.
    pub(crate) async fn ask(&self, number: u128) {
        let mut transaction = organization_transaction(self.pool(), self.organization)
            .await
            .expect("a transaction");
        rescorings::insert(
            &mut transaction,
            self.organization,
            self.examination,
            (
                Replacement::Item {
                    item: ItemId::from(Uuid::from_u128(number)),
                    version: 2,
                },
                "Wrong key",
            ),
            Actor::StaffMember(Uuid::from_u128(7).into()),
            &format!("rescoring {number}"),
        )
        .await
        .expect("the rescoring is stored");
        transaction.commit().await.expect("it stays");
    }

    /// Records that the kernel has accepted each rescoring asked for.
    async fn accept(&self) {
        self.run(
            "UPDATE rescorings SET number = (SELECT count(*) FROM rescorings)
             WHERE number IS NULL",
        )
        .await;
    }

    /// Has the kernel refuse the rescoring asked for last.
    async fn refuse(&self) {
        self.run("DELETE FROM rescorings WHERE number IS NULL")
            .await;
        self.resume().await;
    }

    /// Ends the rescorings asked for, as the follower does.
    pub(crate) async fn end(&self) {
        self.accept().await;
        self.run("UPDATE examinations SET rescorings_ended = (SELECT max(number) FROM rescorings)")
            .await;
        let mut transaction = organization_transaction(self.pool(), self.organization)
            .await
            .expect("a transaction");
        let outcomes = ["SCORE", "PASS"].map(str::to_owned);
        rescoring_changes::end(&mut transaction, self.examination, &outcomes)
            .await
            .expect("the end is kept");
        cohort_scoring::make_due(&mut transaction, &[self.examination])
            .await
            .expect("the cohort scores are due");
        results::resume(&mut transaction, self.examination)
            .await
            .expect("the results are compared");
        transaction.commit().await.expect("the changes stay");
    }

    /// Has what waited for the results to count go on, where they do.
    async fn resume(&self) {
        let mut transaction = organization_transaction(self.pool(), self.organization)
            .await
            .expect("a transaction");
        results::resume(&mut transaction, self.examination)
            .await
            .expect("what waited goes on");
        transaction.commit().await.expect("the changes stay");
    }

    /// States a cohort score, which a computation has written.
    async fn with_cohort_score(&self) {
        let scores = json!([{ "method": "standardised", "source": "SCORE", "target": "SCALED",
            "mean": 500, "standard_deviation": 100 }]);
        sqlx::query("UPDATE examinations SET cohort_scores = $1")
            .bind(&scores)
            .execute(self.pool())
            .await
            .expect("the cohort score is stated");
        self.run(
            "INSERT INTO cohort_computations (organization_id, examination_id, ended_at, scale)
             SELECT organization_id, examination_id, now(), '[]' FROM examinations",
        )
        .await;
    }

    /// Has an essay await a mark, and the computation of the cohort scores that
    /// is due find that it does, which asks the kernel for nothing.
    async fn await_a_mark(&self) {
        let essay = NewResponse {
            examination: self.examination,
            entry: self.entries[0],
            attempt: &AttemptId::from("att_essay".to_owned()),
            key: "ESSAY",
            title: "Red planet, essay",
            number: None,
            outcomes: &["SCORE".to_owned()],
        };
        let mut transaction = organization_transaction(self.pool(), self.organization)
            .await
            .expect("a transaction");
        marking::insert(&mut transaction, self.organization, &[essay])
            .await
            .expect("the essay to mark");
        transaction.commit().await.expect("it stays");
        let database = &self.instance.database;
        let tenant = database.tenant(self.organization, KERNEL).await;
        cohort_scoring::compute_due(&tenant)
            .await
            .expect("the kernel is not asked");
    }

    /// Ends the computation of the cohort scores that is due, as one that has
    /// written them does.
    async fn compute_cohort_scores(&self) {
        self.run("UPDATE cohort_computations SET due_at = NULL, ended_at = now(), scale = '[]'")
            .await;
        self.resume().await;
    }

    /// The changes, in their order.
    pub(crate) async fn changes(&self) -> Vec<Change> {
        sqlx::query_as(
            "SELECT record.reference, (scores_before -> 'SCORE')::float8,
                    (scores_after -> 'SCORE')::float8, rank_before, rank_after
             FROM rescoring_changes
             JOIN entries USING (organization_id, entry_id)
             JOIN candidate_records AS record USING (organization_id, candidate_record_id)
             ORDER BY position",
        )
        .fetch_all(self.pool())
        .await
        .expect("the changes")
    }

    /// How many rescorings are named as the last that ended, and how many
    /// scores and ranks they changed.
    async fn counted(&self) -> Option<(i32, i32, i32)> {
        sqlx::query_as(
            "SELECT cardinality(rescorings), scores_changed, ranks_changed
             FROM rescoring_comparisons WHERE ended_at IS NOT NULL AND to_compare IS NULL",
        )
        .fetch_optional(self.pool())
        .await
        .expect("the comparison")
    }

    /// How many of the results that the last rescoring changed are gone.
    async fn gone(&self) -> i32 {
        sqlx::query_scalar("SELECT no_longer_listed FROM rescoring_comparisons")
            .fetch_one(self.pool())
            .await
            .expect("the comparison")
    }

    /// How many rows are kept of what stood before a rescoring, and of what one
    /// changed.
    async fn kept(&self) -> (i64, i64) {
        sqlx::query_as(
            "SELECT (SELECT count(*) FROM results_before_rescoring),
                    (SELECT count(*) FROM rescoring_changes)",
        )
        .fetch_one(self.pool())
        .await
        .expect("the rows")
    }
}

/// The change of the candidate `reference`.
fn change(
    reference: &str,
    scores: (Option<f64>, Option<f64>),
    ranks: (Option<i32>, Option<i32>),
) -> Change {
    (reference.to_owned(), scores.0, scores.1, ranks.0, ranks.1)
}

/// platform/rescoring#Scores and ranks before and after
#[tokio::test]
async fn a_rescoring_lists_each_score_and_rank_it_changed_from_the_greatest_gain_on() {
    let ranked = Ranked::with([4.0, 3.0, 3.0, 3.0]).await;
    ranked.ask(1).await;
    ranked.score(1, Some(4.0)).await;
    ranked.score(3, Some(2.0)).await;
    // 4.2 and 4.199999999999999 are one score, and so are these.
    ranked.score(0, Some(4.000_000_000_000_001)).await;

    ranked.end().await;

    assert_eq!(
        ranked.changes().await,
        [
            change("2027-0043", (Some(3.0), Some(4.0)), (Some(2), Some(1))),
            change("2027-0044", (Some(3.0), Some(3.0)), (Some(2), Some(3))),
            change("2027-0045", (Some(3.0), Some(2.0)), (Some(2), Some(4))),
        ]
    );
    assert_eq!(ranked.counted().await, Some((1, 2, 3)));
    assert_eq!(ranked.kept().await, (0, 3), "what stood before is dropped");
}

/// platform/rescoring#Key corrected at the pass mark
#[tokio::test]
async fn whoever_no_longer_passes_comes_first_and_then_whoever_passes_now() {
    let ranked = Ranked::with([3.5, 3.0, 2.0, 3.0]).await;
    let pass_at_3 = "UPDATE entry_attempts SET numeric_outcomes = numeric_outcomes ||
         jsonb_build_object('PASS', ((numeric_outcomes ->> 'SCORE')::numeric >= 3)::integer)";
    ranked.run(pass_at_3).await;
    ranked.ask(1).await;
    for (position, score) in [(1, 4.0), (2, 3.0), (3, 2.0)] {
        ranked.score(position, Some(score)).await;
    }
    ranked.run(pass_at_3).await;

    ranked.end().await;

    assert_eq!(
        ranked.changes().await,
        [
            change("2027-0045", (Some(3.0), Some(2.0)), (Some(2), Some(4))),
            change("2027-0044", (Some(2.0), Some(3.0)), (Some(4), Some(3))),
            change("2027-0043", (Some(3.0), Some(4.0)), (Some(2), Some(1))),
            change("2027-0042", (Some(3.5), Some(3.5)), (Some(1), Some(2))),
        ]
    );
    let passes: (i32, i32) =
        sqlx::query_as("SELECT passes_lost, passes_gained FROM rescoring_comparisons")
            .fetch_one(ranked.pool())
            .await
            .expect("the comparison");
    assert_eq!(passes, (1, 1));
}

/// platform/rescoring#Score taken by a rescoring
/// platform/rescoring#Mark given while a rescoring runs
#[tokio::test]
async fn a_result_without_a_score_any_more_comes_first_and_one_marked_meanwhile_is_left_out() {
    let ranked = Ranked::with([4.0, 3.0, 3.0, 3.0]).await;
    ranked
        .run(
            "UPDATE entry_attempts SET finalized_at = NULL, numeric_outcomes = '{}'
             WHERE attempt_id LIKE '%003'",
        )
        .await;
    ranked.rank().await;
    ranked.ask(1).await;
    ranked.score(2, None).await;
    ranked.score(3, Some(1.0)).await;

    ranked.end().await;

    let taken = change("2027-0044", (Some(3.0), None), (Some(2), None));
    assert_eq!(ranked.changes().await, [taken]);
    ranked.ask(2).await;
    ranked.score(2, Some(5.0)).await;
    ranked.end().await;
    assert_eq!(
        ranked.changes().await,
        [
            change("2027-0044", (None, Some(5.0)), (None, Some(1))),
            change("2027-0042", (Some(4.0), Some(4.0)), (Some(1), Some(2))),
            change("2027-0043", (Some(3.0), Some(3.0)), (Some(2), Some(3))),
            change("2027-0045", (Some(1.0), Some(1.0)), (Some(3), Some(4))),
        ],
        "a later rescoring gives the score back"
    );
}

/// platform/rescoring#Processing of another question stopped
#[tokio::test]
async fn a_score_that_rests_on_no_stopped_question_is_neither_gone_nor_new() {
    let ranked = Ranked::with([4.0, 3.0, 2.0, 1.0]).await;
    ranked.ask(1).await;
    ranked
        .run(
            "UPDATE entry_attempts SET finalized_at = NULL, processing_stopped = true
             WHERE attempt_id LIKE '%003'",
        )
        .await;

    ranked.end().await;

    let unranked = change("2027-0045", (Some(1.0), Some(1.0)), (Some(4), None));
    assert_eq!(ranked.changes().await, [unranked]);
    ranked.ask(2).await;
    ranked.end().await;
    assert_eq!(ranked.changes().await, [], "it stopped before as well");
}

/// platform/rescoring#Adjudication that lasts through a rescoring
/// platform/rescoring#Mark on its way as a rescoring is asked for
#[tokio::test]
async fn a_result_whose_mark_is_being_changed_is_compared_by_the_mark_it_has_and_by_no_rank() {
    let ranked = Ranked::with([4.0, 3.0, 2.0, 1.0]).await;
    ranked.ask(1).await;
    ranked
        .run(
            "INSERT INTO responses (organization_id, response_id, examination_id, entry_id,
                                    attempt_id, item_key, item_title, outcomes, state, scored)
             SELECT organization_id, gen_random_uuid(), examination_id, entry_id,
                    attempt.attempt_id, 'ESSAY', 'Red planet, essay', '{SCORE}',
                    'awaiting_adjudication', true
             FROM entry_attempts AS attempt JOIN entries USING (organization_id, entry_id)
             WHERE attempt.attempt_id LIKE '%001'",
        )
        .await;

    ranked.end().await;

    assert_eq!(
        ranked.changes().await,
        [
            change("2027-0044", (Some(2.0), Some(2.0)), (Some(3), Some(2))),
            change("2027-0045", (Some(1.0), Some(1.0)), (Some(4), Some(3))),
        ]
    );
    ranked.ask(2).await;
    ranked.run("UPDATE responses SET state = 'settled'").await;
    ranked.score(1, Some(3.5)).await;
    ranked.end().await;
    let rescored = change("2027-0043", (Some(3.0), Some(3.5)), (None, None));
    assert!(ranked.changes().await.contains(&rescored));

    ranked
        .run("UPDATE responses SET state = 'awaiting_adjudication'")
        .await;
    ranked.score(1, None).await;
    ranked.ask(3).await;
    ranked.run("UPDATE responses SET state = 'settled'").await;
    ranked.score(1, Some(3.0)).await;
    ranked.end().await;
    let processed = change("2027-0043", (None, Some(3.0)), (None, None));
    assert_eq!(
        ranked.changes().await[0],
        processed,
        "its processing had stopped too"
    );
}

/// The kernel holds the cohort score that rests on the mark before.
///
/// platform/rescoring#Adjudication that lasts through a rescoring
#[tokio::test]
async fn a_cohort_score_that_is_due_at_the_end_of_a_rescoring_is_not_said_to_be_gone() {
    let ranked = Ranked::with([4.0, 3.0, 2.0, 1.0]).await;
    ranked.with_cohort_score().await;
    ranked
        .run(
            r#"UPDATE examinations SET cohort_scores =
                   jsonb_set(cohort_scores, '{0}', cohort_scores -> 0
                             || '{"source": "RAW", "target": "SCORE"}')"#,
        )
        .await;
    ranked.ask(1).await;
    ranked.score(3, None).await;
    ranked.end().await;
    ranked
        .run(
            "UPDATE entries SET cohort_scores_due_at = 'infinity'
             WHERE entry_id IN (SELECT entry_id FROM entry_attempts
                                WHERE attempt_id LIKE ANY ('{%002,%003}'))",
        )
        .await;

    ranked.compute_cohort_scores().await;

    let taken = change("2027-0045", (Some(1.0), None), (Some(4), None));
    assert_eq!(ranked.changes().await, [taken]);
}

/// A total that adds an interview is the source of the cohort score, and the
/// score rests on neither.
///
/// platform/rescoring#Point taken from a candidate without an interview
#[tokio::test]
async fn a_score_beside_a_cohort_score_that_is_due_is_compared_as_it_stands() {
    for chosen in [None, Some("cancelled")] {
        let ranked = Ranked::with([4.0, 3.0, 2.0, 1.0]).await;
        ranked.with_cohort_score().await;
        ranked
            .run(
                r#"UPDATE examinations SET cohort_scores =
                       jsonb_set(cohort_scores, '{0,source}', '"TOTAL"')"#,
            )
            .await;
        sqlx::query("UPDATE entry_attempts SET chosen = $2 WHERE entry_id = $1")
            .bind(ranked.entries[3].uuid())
            .bind(chosen)
            .execute(ranked.pool())
            .await
            .expect("the choice is made");
        ranked.rank().await;
        let have_due = "UPDATE entries SET cohort_scores_due_at = 'infinity'
                        WHERE entry_id IN (SELECT entry_id FROM entry_attempts
                                           WHERE attempt_id LIKE '%003')";
        ranked.run(have_due).await;
        ranked.ask(1).await;
        ranked.end().await;
        ranked.compute_cohort_scores().await;
        assert_eq!(ranked.changes().await, [], "{chosen:?}: nothing changed");

        ranked.ask(2).await;
        ranked
            .run(
                "UPDATE entry_attempts SET numeric_outcomes = '{ \"SCORE\": 0.5 }'
                 WHERE attempt_id LIKE '%003'",
            )
            .await;
        ranked.end().await;
        ranked.run(have_due).await;
        ranked.compute_cohort_scores().await;

        let taken = change("2027-0045", (Some(1.0), Some(0.5)), (None, None));
        assert_eq!(ranked.changes().await, [taken], "{chosen:?}");
    }
}

/// platform/rescoring#Result that awaits its mark
#[tokio::test]
async fn a_result_that_awaited_a_mark_is_compared_by_the_scores_it_held() {
    let ranked = Ranked::with([4.0, 3.0, 2.0, 1.0]).await;
    ranked
        .run("UPDATE entry_attempts SET finalized_at = NULL WHERE attempt_id LIKE '%001'")
        .await;
    ranked.rank().await;
    ranked.ask(1).await;
    ranked.score(1, Some(2.0)).await;

    ranked.end().await;

    let marked = change("2027-0043", (Some(3.0), Some(2.0)), (None, None));
    let overtaken = change("2027-0045", (Some(1.0), Some(1.0)), (Some(3), Some(4)));
    assert_eq!(ranked.changes().await, [marked, overtaken]);
}

/// platform/rescoring#Cancelled result
#[tokio::test]
async fn a_cancelled_result_that_a_rescoring_changed_is_listed_without_a_rank() {
    let ranked = Ranked::with([4.0, 3.0, 2.0, 1.0]).await;
    ranked
        .run("UPDATE entry_attempts SET chosen = 'cancelled' WHERE attempt_id LIKE '%000'")
        .await;
    ranked.rank().await;
    ranked.ask(1).await;
    ranked.score(0, Some(3.0)).await;
    ranked.score(1, Some(3.5)).await;

    ranked.end().await;

    let cancelled = change("2027-0042", (Some(4.0), Some(3.0)), (None, None));
    let kept = change("2027-0043", (Some(3.0), Some(3.5)), (Some(1), Some(1)));
    assert_eq!(ranked.changes().await, [cancelled, kept]);
}

/// platform/rescoring#Second rescoring before the first has ended
#[tokio::test]
async fn two_rescorings_of_which_one_begins_before_the_other_ends_are_compared_as_one() {
    let ranked = Ranked::with([4.0, 3.0, 2.0, 1.0]).await;
    ranked.ask(1).await;
    ranked.score(3, Some(2.0)).await;
    ranked.rank().await;
    ranked.ask(2).await;
    ranked.score(3, Some(3.0)).await;
    let both = [
        change("2027-0045", (Some(1.0), Some(3.0)), (Some(4), Some(2))),
        change("2027-0044", (Some(2.0), Some(2.0)), (Some(3), Some(4))),
    ];

    ranked.end().await;

    assert_eq!(ranked.changes().await, both);
    assert_eq!(ranked.counted().await, Some((2, 1, 2)));
    // The kernel says of each that it has ended where the second began after
    // the end of the first, which the assessment platform had not read.
    ranked.score(0, Some(5.0)).await;
    ranked.end().await;
    assert_eq!(ranked.counted().await, Some((2, 2, 2)));
    ranked.ask(3).await;
    ranked.end().await;
    assert_eq!(ranked.changes().await, []);
    assert_eq!(ranked.counted().await, Some((1, 0, 0)));
    ranked.ask(1).await;
    ranked.ask(3).await;
    assert_eq!(ranked.kept().await, (0, 0), "a repeat copies nothing");
}

/// A request the kernel refused leaves no rescoring behind.
///
/// platform/rescoring#Refused rescoring after one that ended
#[tokio::test]
async fn a_refused_rescoring_leaves_the_changes_of_the_last_and_the_next_compares_with_its_own_start()
 {
    let ranked = Ranked::with([4.0, 3.0, 2.0, 1.0]).await;
    ranked.ask(1).await;
    ranked.score(3, Some(5.0)).await;
    ranked.end().await;
    let first = ranked.changes().await;
    assert_eq!(first.len(), 4);

    ranked.ask(2).await;
    ranked.refuse().await;

    assert_eq!(ranked.changes().await, first);
    assert_eq!(ranked.counted().await, Some((1, 1, 4)));
    // A mark corrected since is no change of the rescoring after it.
    ranked.score(0, Some(4.5)).await;
    ranked.ask(3).await;
    ranked.score(1, Some(3.5)).await;
    ranked.end().await;
    let next = change("2027-0043", (Some(3.0), Some(3.5)), (Some(3), Some(3)));
    assert_eq!(ranked.changes().await, [next]);
}

#[tokio::test]
async fn nothing_is_said_of_a_rescoring_that_another_client_of_the_kernel_asked_for() {
    let ranked = Ranked::with([4.0, 3.0, 2.0, 1.0]).await;
    ranked.ask(1).await;
    ranked.score(3, Some(5.0)).await;
    ranked.end().await;
    assert_eq!(ranked.counted().await, Some((1, 1, 4)));

    ranked.score(3, Some(1.0)).await;
    ranked.end().await;

    assert_eq!(ranked.counted().await, None);
    assert_eq!(ranked.kept().await, (0, 0));
}

/// platform/rescoring#Cohort scores that await a mark
#[tokio::test]
async fn a_rescoring_is_compared_once_the_cohort_scores_that_await_a_mark_are_taken_away() {
    let ranked = Ranked::with([4.0, 3.0, 2.0, 1.0]).await;
    ranked.with_cohort_score().await;
    ranked.ask(1).await;
    ranked.score(3, Some(1.0)).await;
    ranked.score(2, Some(0.5)).await;
    ranked.end().await;
    assert_eq!(ranked.counted().await, None, "a computation is due");
    ranked.await_a_mark().await;
    assert_eq!(ranked.counted().await, None, "a mark is awaited");

    // As a change of the settings does, for which the kernel is asked.
    ranked
        .run("UPDATE examinations SET cohort_scores = '[]'")
        .await;
    let mut transaction = organization_transaction(ranked.pool(), ranked.organization)
        .await
        .expect("a transaction");
    cohort_scoring::restart(&mut transaction, ranked.examination)
        .await
        .expect("no computation is to come");
    transaction.commit().await.expect("the changes stay");
    assert_eq!(ranked.counted().await, Some((1, 1, 2)));
    assert_eq!(
        ranked.changes().await,
        [
            change("2027-0045", (Some(1.0), Some(1.0)), (Some(4), Some(3))),
            change("2027-0044", (Some(2.0), Some(0.5)), (Some(3), Some(4))),
        ]
    );
}

/// platform/rescoring#Second rescoring before the cohort scores are computed
#[tokio::test]
async fn a_rescoring_asked_for_before_the_cohort_scores_are_computed_is_compared_with_the_first() {
    let ranked = Ranked::with([4.0, 3.0, 2.0, 1.0]).await;
    ranked.with_cohort_score().await;
    ranked.ask(1).await;
    ranked.score(3, Some(5.0)).await;
    ranked.end().await;
    ranked.ask(2).await;
    ranked.accept().await;
    ranked.compute_cohort_scores().await;
    assert_eq!(ranked.counted().await, None, "the second runs");

    ranked.score(2, Some(6.0)).await;
    ranked.end().await;
    ranked.compute_cohort_scores().await;

    assert_eq!(
        ranked.changes().await,
        [
            change("2027-0044", (Some(2.0), Some(6.0)), (Some(3), Some(1))),
            change("2027-0045", (Some(1.0), Some(5.0)), (Some(4), Some(2))),
            change("2027-0042", (Some(4.0), Some(4.0)), (Some(1), Some(3))),
            change("2027-0043", (Some(3.0), Some(3.0)), (Some(2), Some(4))),
        ]
    );
    assert_eq!(ranked.counted().await, Some((2, 2, 4)));
}

/// platform/rescoring#Refused rescoring before the cohort scores are computed
#[tokio::test]
async fn a_rescoring_is_compared_once_the_next_which_the_kernel_was_asked_for_is_refused() {
    let ranked = Ranked::with([4.0, 3.0, 2.0, 1.0]).await;
    ranked.with_cohort_score().await;
    ranked.ask(1).await;
    ranked.score(3, Some(5.0)).await;
    ranked.end().await;
    ranked.ask(2).await;

    ranked.compute_cohort_scores().await;

    assert_eq!(ranked.counted().await, None, "the second may run");
    ranked.refuse().await;
    assert_eq!(ranked.counted().await, Some((1, 1, 4)));
    ranked.ask(3).await;
    ranked.end().await;
    ranked.compute_cohort_scores().await;
    assert_eq!(ranked.changes().await, [], "compared with its own start");
    assert_eq!(ranked.counted().await, Some((1, 0, 0)));
}

/// One candidate is erased and one withdrawn, before the end of a second
/// rescoring and after the end of the first, and the examination deleted.
///
/// platform/rescoring#Candidates gone since
#[tokio::test]
async fn what_is_kept_of_a_candidate_goes_with_their_erasure_and_withdrawal_and_the_examination() {
    let ranked = Ranked::with([4.0, 3.0, 2.0, 1.0]).await;
    let session = ranked.administrator().await;
    ranked.ask(1).await;
    ranked.score(3, Some(5.0)).await;
    ranked.end().await;
    ranked.ask(2).await;
    assert_eq!(ranked.kept().await, (4, 4));

    ranked.erase(&session, 0).await;
    let withdrawal = format!(
        "/v1/examinations/{}/entries/{}/withdrawal",
        ranked.examination, ranked.entries[1]
    );
    let reason = json!({ "reason": "Registered twice" });
    let withdrawn = ranked.instance.post(&withdrawal, &session, &reason).await;
    assert_eq!(withdrawn.status(), StatusCode::OK, "{}", withdrawn.text());

    assert_eq!(ranked.kept().await, (2, 2));
    assert_eq!(ranked.gone().await, 2);
    let left: Vec<Uuid> = sqlx::query_scalar(
        "SELECT entry_id FROM results_before_rescoring UNION SELECT entry_id FROM rescoring_changes
         ORDER BY entry_id",
    )
    .fetch_all(ranked.pool())
    .await
    .expect("the entries kept");
    let mut others: Vec<Uuid> = ranked.entries[2..]
        .iter()
        .map(|entry| entry.uuid())
        .collect();
    others.sort_unstable();
    assert_eq!(left, others);
    ranked.end().await;
    // The candidate with 2 points moves up from the fourth rank to the second.
    assert_eq!(ranked.counted().await, Some((1, 0, 1)));
    assert_eq!(ranked.gone().await, 0);
    ranked.ask(3).await;
    ranked.run("DELETE FROM examinations").await;
    assert_eq!(ranked.kept().await, (0, 0));
}

/// platform/rescoring#Candidates gone since
#[tokio::test]
async fn what_is_kept_of_a_candidate_goes_with_a_move_to_another_examination() {
    let ranked = Ranked::with([2.0, 1.0, 0.0, 0.0]).await;
    // An entry of a closed examination is not moved.
    ranked
        .run("UPDATE examinations SET state = 'published'")
        .await;
    let session = ranked
        .instance
        .staff_session(
            ranked.organization,
            "rina@example.org",
            &[Role::Invigilator],
        )
        .await;
    ranked.ask(1).await;
    ranked.score(1, Some(5.0)).await;
    ranked.end().await;
    ranked.ask(2).await;
    let kept = ranked.kept().await;
    let attempt: String = sqlx::query_scalar("SELECT attempt_id FROM entries WHERE entry_id = $1")
        .bind(ranked.entries[1].uuid())
        .fetch_one(ranked.pool())
        .await
        .expect("the attempt");
    let request = json!({
        "examination": make_up(ranked.pool(), 1).await,
        "reason": "Taken ill, 09:20",
        "attempt": attempt,
        "attempt_open": false,
    });

    let path = format!(
        "/v1/examinations/{}/entries/{}/move",
        ranked.examination, ranked.entries[1]
    );
    let moved = ranked.instance.post(&path, &session, &request).await;

    assert_eq!(moved.status(), StatusCode::OK, "{}", moved.text());
    assert_eq!(ranked.kept().await, (kept.0 - 1, kept.1 - 1));
}

/// The copy of what stands, and its comparison with what every entry got.
#[tokio::test]
async fn a_rescoring_is_compared_in_the_same_statements_for_4_results_as_for_100() {
    let mut sent = Vec::new();
    for entries in [4_u8, 100] {
        let instance = Instance::on(PlatformDatabase::create_logged().await, KERNEL).await;
        let scores: Vec<f64> = (0..entries).map(f64::from).collect();
        let ranked = Ranked::on(instance, &scores).await;
        let database = &ranked.instance.database;
        let ((), asked) = Box::pin(database.statements_of(ranked.ask(1))).await;
        ranked
            .run(
                "UPDATE entry_attempts SET numeric_outcomes = jsonb_build_object(
                     'SCORE', 200 - (numeric_outcomes -> 'SCORE')::float8)",
            )
            .await;
        let ((), ended) = Box::pin(database.statements_of(ranked.end())).await;
        let changed = i32::from(entries);
        assert_eq!(
            ranked.counted().await,
            Some((1, changed, changed)),
            "each score, and with it each rank"
        );
        sent.push((asked, ended));
    }
    assert_eq!(sent[0], sent[1]);
}
