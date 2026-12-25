//! The rank an examination states, checked against the test it offers, and
//! the ranks of its entries when it changes as a result does.

use std::time::Duration;

use provatia_kernel_testing::recording::RecordingProxy;
use provatia_platform::access::Role;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::{SendChecked, wait_for_locks};
use crate::release_at_completion::read_results;
use crate::score_board::{board, with_board};
use crate::support::{
    Published, end, essay_package, examination_package, open_window, read, section_scores,
    taken_attempt, within, write_essay_and_end,
};

/// The rank of SKD CPNS, which its candidates read.
fn skd_cpns() -> Value {
    json!({ "outcomes": ["SCORE", "TKP", "TIU", "TWK"], "shown_to_candidates": true })
}

/// The field each fault of the refusal `answer` names.
fn faults(answer: &Value) -> Vec<&str> {
    answer["errors"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|fault| fault["field"].as_str())
        .collect()
}

/// platform/examinations#Rank of SKD CPNS
#[tokio::test]
async fn an_examination_states_the_outcomes_it_ranks_by_in_order() {
    let mut members = open_window();
    members["rank"] = skd_cpns();

    let published = Published::of_members((&section_scores(), 1), &members).await;

    assert_eq!(published.read().await["rank"], skd_cpns());
}

/// platform/examinations#Rank by a text outcome
/// platform/examinations#Six outcomes of a rank
/// platform/examinations#Rank read where candidates read nothing
#[tokio::test]
async fn a_rank_by_text_by_six_outcomes_or_read_where_nothing_is_read_is_refused() {
    let score = r#"<qti-outcome-declaration identifier="SCORE""#;
    let level = r#"<qti-outcome-declaration identifier="LEVEL" cardinality="single" base-type="identifier"/>"#;
    let package = examination_package(&[(score, &format!("{level}{score}"))]);
    let published = Published::of_package(&package, 1).await;
    let rank = |outcomes: &[&str]| json!({ "outcomes": outcomes, "shown_to_candidates": true });

    let text = published.change(&json!({ "rank": rank(&["LEVEL"]) })).await;
    let six = published
        .change(&json!({ "rank": rank(&["SCORE"; 6]) }))
        .await;
    let nothing = published
        .change(&json!({ "candidates_read": "nothing", "rank": rank(&["SCORE"]) }))
        .await;

    for (refused, field) in [
        (text, "/rank/outcomes/0"),
        (six, "/rank/outcomes"),
        (nothing, "/rank/shown_to_candidates"),
    ] {
        assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(faults(&refused.json()), [field]);
    }
    assert!(published.read().await.get("rank").is_none());
}

/// The second result becomes final while a change that states the rank has
/// ranked the first and is not committed: the entry is ranked with it.
///
/// platform/results#Reading a rank
#[tokio::test]
async fn a_result_final_while_the_rank_is_being_changed_is_ranked() {
    let published = Published::with_entries(2).await;
    let mut sessions = Vec::new();
    for (entry, _) in &published.codes {
        let entry_token = published.enter(*entry).await;
        assert_eq!(published.admit(*entry).await.status(), StatusCode::OK);
        sessions.push(taken_attempt(&published, &entry_token).await);
    }
    let pool = &published.instance.database.pool;
    end(&sessions[0].0, &sessions[0].1).await;
    published.final_results(1).await;
    // Holds the change between its ranks and its commit, which no request
    // can be timed to.
    let mut held = pool.begin().await.expect("a transaction");
    sqlx::query("LOCK TABLE audit_records IN EXCLUSIVE MODE")
        .execute(&mut *held)
        .await
        .expect("the audit trail is locked");
    let rank = json!({ "rank": { "outcomes": ["SCORE"], "shown_to_candidates": false } });

    let (changed, ()) = tokio::join!(published.change(&rank), async {
        wait_for_locks(pool, 1).await;
        end(&sessions[1].0, &sessions[1].1).await;
        tokio::select! {
            () = wait_for_locks(pool, 2) => {}
            () = published.final_results(2) => {}
        }
        held.commit().await.expect("the audit trail is let go");
    });

    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let path = format!("/v1/examinations/{}/results", published.examination);
    published.final_results(2).await;
    published.compute_ranks().await;
    let listed = read(&published.instance, &administrator, &path).await;
    let ranked: Vec<&Value> = listed["data"]
        .as_array()
        .expect("the results")
        .iter()
        .map(|entry| &entry["rank"]["ranked"])
        .collect();
    assert_eq!(ranked, [&json!(2), &json!(2)]);
}

/// The results of the entry at `position` among `listed`, those of
/// `published`.
fn of_entry<'a>(published: &Published, listed: &'a Value, position: usize) -> &'a Value {
    let entry = published.codes[position].0.to_string();
    listed["data"]
        .as_array()
        .expect("the results")
        .iter()
        .find(|results| results["entry"] == entry.as_str())
        .expect("the entry")
}

/// The ranks computed after the first of two marks are due again after the
/// second, no sooner than 15 seconds later, which the release does not wait
/// for.
///
/// platform/results#Release after the last mark
#[tokio::test]
async fn a_release_after_the_last_mark_gives_each_candidate_their_rank_among_all() {
    let mut members = open_window();
    members["candidates_read"] = json!("score");
    members["rank"] = json!({ "outcomes": ["SCORE"], "shown_to_candidates": true });
    let published = Published::by_administrator((&essay_package(), 2), &members).await;
    for (entry, _) in &published.codes {
        let entry_token = published.started(*entry).await;
        write_essay_and_end(&published, &entry_token).await;
    }
    within(Duration::from_secs(30), || async {
        published.responses().await == 2
    })
    .await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let marker = published
        .staff_session("budi@example.org", &[Role::Marker])
        .await;
    for marked in 1..=2 {
        let taken: Value = published.take(&marker).await.json();
        let response = taken["id"].as_str().expect("an identifier");
        let mark = json!({ "SCORE": 4 });
        let recorded = published.mark(&marker, response, &mark).await;
        assert_eq!(recorded.status(), StatusCode::CREATED);
        published.final_results(marked).await;
        if marked == 1 {
            published.compute_ranks().await;
        }
    }

    let released = published.release(&published.session, None).await;

    assert_eq!(released.status(), StatusCode::OK, "{}", released.text());
    for (entry, _) in &published.codes {
        let token = published.enter(*entry).await;
        let results = read_results(&published, &token).await;
        assert_eq!(results["rank"]["ranked"], 2, "{results}");
    }
}

/// The first candidate is terminated, the second ends their attempt, and the
/// close ends the attempt of the third.
///
/// platform/results#Terminated attempt read by staff
/// platform/results#Terminated attempt read by its candidate
/// platform/results#Attempts ended by a close or a move
/// platform/results#Export of a terminated attempt
/// platform/score-board#Attempt terminated for misconduct
#[tokio::test]
async fn a_terminated_attempt_has_no_rank_and_no_row_of_the_board_and_one_a_close_ended_has_both() {
    let mut members = with_board();
    members["rank"] = json!({ "outcomes": ["SCORE"], "shown_to_candidates": true });
    let files = provatia_service_testing::content::files();
    let published = Published::by_administrator((&files, 3), &members).await;
    let administrator = &published.session;
    let mut entry_tokens = Vec::new();
    let mut sessions = Vec::new();
    for (entry, _) in &published.codes {
        let entry_token = published.enter(*entry).await;
        sessions.push(taken_attempt(&published, &entry_token).await);
        entry_tokens.push(entry_token);
    }

    let termination = format!("entries/{}/termination", published.codes[0].0);
    let terminated = published.act(&termination).await;
    assert_eq!(terminated.status(), StatusCode::OK, "{}", terminated.text());
    end(&sessions[1].0, &sessions[1].1).await;
    published.completed(2).await;

    let path = format!("/v1/examinations/{}/results", published.examination);
    within(Duration::from_secs(30), || async {
        published.compute_ranks().await;
        let listed = read(&published.instance, administrator, &path).await;
        of_entry(&published, &listed, 1)["rank"]["ranked"] == 1
    })
    .await;
    let mut told = Vec::new();
    for entry_token in &entry_tokens[..2] {
        let results: Value = published
            .as_candidate(Method::GET, "/v1/entry/results", entry_token)
            .await
            .json();
        assert!(results["results"][0]["outcomes"].is_array(), "{results}");
        told.push(results["rank_given_at"].is_string());
    }
    assert_eq!(told, [false, true]);

    assert_eq!(published.close().await.status(), StatusCode::OK);
    published.completed(3).await;
    within(Duration::from_secs(30), || async {
        published.compute_ranks().await;
        let listed = read(&published.instance, administrator, &path).await;
        of_entry(&published, &listed, 2)["rank"]["ranked"] == 2
    })
    .await;
    let listed = read(&published.instance, administrator, &path).await;
    let read_of = |position| {
        let results = of_entry(&published, &listed, position);
        (
            results.get("rank").is_some(),
            results["attempts"][0]["terminated"] == true,
        )
    };
    assert_eq!(
        [read_of(0), read_of(1), read_of(2)],
        [(false, true), (true, false), (true, false)]
    );

    within(Duration::from_secs(15), || async {
        let (_, shown) = board(&published.instance, &published.examination, 1).await;
        shown["rows"].as_array().is_some_and(|rows| rows.len() == 2)
    })
    .await;
    let (_, shown) = board(&published.instance, &published.examination, 1).await;
    let on_board: Vec<&Value> = shown["rows"]
        .as_array()
        .expect("the rows")
        .iter()
        .map(|row| &row["number"])
        .collect();
    let number = |position| &of_entry(&published, &listed, position)["entry_number"];
    assert!(!on_board.contains(&number(0)), "{on_board:?}");
    assert!(on_board.contains(&number(1)) && on_board.contains(&number(2)));

    let exported = published
        .instance
        .with_session(Method::GET, &format!("{path}/export"), administrator)
        .send_checked()
        .await;
    let mut lines = exported
        .text()
        .lines()
        .map(|line| line.split(',').collect());
    let columns: Vec<&str> = lines.next().expect("the columns");
    let column = |name: &str| {
        columns
            .iter()
            .position(|column| *column == name)
            .expect("the column")
    };
    let (is_terminated, rank) = (column("terminated"), column("rank"));
    let mut rows: Vec<(bool, bool)> = lines
        .map(|row: Vec<&str>| (row[is_terminated] == "true", row[rank].is_empty()))
        .collect();
    rows.sort_unstable();
    assert_eq!(rows, [(false, false), (false, false), (true, true)]);
}

/// The candidate ends the attempt while the request to terminate it is on
/// its way to the kernel, which refuses it: the completion is followed
/// before the refusal.
///
/// platform/results#Termination the kernel refused
#[tokio::test]
async fn an_entry_whose_termination_the_kernel_refused_is_ranked() {
    let proxy = RecordingProxy::start().await;
    let files = provatia_service_testing::content::files();
    let published = Published::through(proxy.url().as_str(), &files, 1).await;
    let rank = json!({ "rank": { "outcomes": ["SCORE"], "shown_to_candidates": false } });
    let changed = published.change(&rank).await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    let entry = published.entry();
    let entry_token = published.started(entry).await;
    let (session, attempt) = taken_attempt(&published, &entry_token).await;
    let pool = &published.instance.database.pool;
    let ranked = async || -> i64 {
        published.compute_ranks().await;
        sqlx::query_scalar("SELECT count(*) FROM entry_ranks")
            .fetch_one(pool)
            .await
            .expect("the ranks")
    };
    let held = proxy.hold("/termination");

    let termination = format!("entries/{entry}/termination");
    let (refused, ()) = tokio::join!(published.act(&termination), async {
        held.arrived().await;
        end(&session, &attempt).await;
        within(Duration::from_secs(30), || async {
            let is_final: bool = sqlx::query_scalar(
                "SELECT finalized_at IS NOT NULL AND numeric_outcomes IS NOT NULL
                 FROM entry_attempts",
            )
            .fetch_one(pool)
            .await
            .expect("the attempt");
            is_final
        })
        .await;
        assert_eq!(ranked().await, 0);
        held.release();
    });

    assert_eq!(refused.status(), StatusCode::CONFLICT, "{}", refused.text());
    assert_eq!(ranked().await, 1);
}
