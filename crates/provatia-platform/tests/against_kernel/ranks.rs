//! The rank an examination states, checked against the test it offers, and
//! the ranks of its entries when it changes as a result does.

use std::time::Duration;

use provatia_kernel_testing::recording::RecordingProxy;
use provatia_platform::access::Role;
use provatia_platform::id::EntryId;
use provatia_service_testing::content;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::candidate_exports::{document, exported};
use crate::instance::wait_for_locks;
use crate::release_at_completion::{answer, read_results};
use crate::rescoring::rescore_with;
use crate::score_board::{board, with_board};
use crate::support::{
    Published, end, essay_package, examination_package, open_window, section_scores, taken_attempt,
    within, write_essay_and_end,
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

/// platform/ranks#Rank of SKD CPNS
#[tokio::test]
async fn an_examination_states_the_outcomes_it_ranks_by_in_order() {
    let mut members = open_window();
    members["rank"] = skd_cpns();

    let published = Published::of_members((&section_scores(), 1), &members).await;

    assert_eq!(published.read().await["rank"], skd_cpns());
}

/// services/api-conventions#One member of an object
/// services/api-conventions#Member of an object removed
#[tokio::test]
async fn a_change_of_one_member_of_a_rank_keeps_the_others() {
    let mut members = open_window();
    members["rank"] = skd_cpns();
    members["rank"]["cut"] = json!({ "places": 120, "multiple": 3, "label": "3 × kebutuhan" });
    let published = Published::of_members((&section_scores(), 1), &members).await;
    let mut held = published.read().await["rank"].clone();

    let hidden = published
        .change(&json!({ "rank": { "shown_to_candidates": false } }))
        .await;
    held["shown_to_candidates"] = json!(false);
    assert_eq!(hidden.json::<Value>()["rank"], held);

    let wider = published
        .change(&json!({ "rank": { "cut": { "places": 240 } } }))
        .await;
    held["cut"]["places"] = json!(240);
    assert_eq!(wider.json::<Value>()["rank"], held);

    let uncut = published.change(&json!({ "rank": { "cut": null } })).await;
    held.as_object_mut().expect("an object").remove("cut");
    assert_eq!(uncut.json::<Value>()["rank"], held);

    let removed = published.change(&json!({ "rank": null })).await;
    assert_eq!(removed.json::<Value>().get("rank"), None);
    let refused = published
        .change(&json!({ "rank": { "shown_to_candidates": true } }))
        .await;
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(faults(&refused.json()), ["/rank/outcomes"]);
}

/// platform/ranks#Rank by a text outcome
#[tokio::test]
async fn a_rank_by_a_text_outcome_is_refused() {
    let score = r#"<qti-outcome-declaration identifier="SCORE""#;
    let level = r#"<qti-outcome-declaration identifier="LEVEL" cardinality="single" base-type="identifier"/>"#;
    let package = examination_package(&[(score, &format!("{level}{score}"))]);
    let published = Published::of_package(&package, 1).await;

    let refused = published
        .change(&json!({ "rank": { "outcomes": ["SCORE", "LEVEL"], "shown_to_candidates": true } }))
        .await;

    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(faults(&refused.json()), ["/rank/outcomes/1"]);
    assert!(published.read().await.get("rank").is_none());
}

/// The second result becomes final while a change that states the rank has
/// ranked the first and is not committed: the entry is ranked with it.
///
/// platform/ranks#Reading a rank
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
    let listed = published.instance.read(&path, &administrator).await;
    let ranked: Vec<&Value> = listed["data"]
        .as_array()
        .expect("the results")
        .iter()
        .map(|entry| &entry["rank"]["ranked"])
        .collect();
    assert_eq!(ranked, [&json!(2), &json!(2)]);
    let path = format!("/v1/attempts/{}/result", sessions[0].1);
    let result = published.instance.read(&path, &administrator).await;
    assert_eq!(result["rank"], of_entry(&published, &listed, 0)["rank"]);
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
/// platform/ranks#Release after the last mark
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

/// The next computation is due no sooner than 15 seconds after the one that
/// the release makes, which the readings come before.
///
/// platform/ranks#Corrected mark read before the next computation
#[tokio::test]
async fn a_corrected_score_stands_beside_no_rank_until_one_is_computed_from_it() {
    let mut members = open_window();
    members["candidates_read"] = json!("score");
    members["rank"] = json!({
        "outcomes": ["SCORE"],
        "shown_to_candidates": true,
        "cut": { "places": 1, "multiple": 1, "label": "1 × kebutuhan" },
    });
    let published = Published::by_administrator((&essay_package(), 2), &members).await;
    let mut tokens = Vec::new();
    for (entry, _) in &published.codes {
        let entry_token = published.started(*entry).await;
        write_essay_and_end(&published, &entry_token).await;
        tokens.push(entry_token);
    }
    within(Duration::from_secs(30), || async {
        published.responses().await == 2
    })
    .await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let marker = published
        .staff_session("budi@example.org", &[Role::Marker])
        .await;
    let mut responses = Vec::new();
    for mark in [3, 2] {
        let taken: Value = published.take(&marker).await.json();
        let response = taken["id"].as_str().expect("an identifier").to_owned();
        let mark = json!({ "SCORE": mark });
        let recorded = published.mark(&marker, &response, &mark).await;
        assert_eq!(recorded.status(), StatusCode::CREATED);
        responses.push(response);
    }
    published.final_results(2).await;
    let released = published.release(&published.session, None).await;
    assert_eq!(released.status(), StatusCode::OK, "{}", released.text());
    // Of each result, by its score, the rank and whether it is within the cut,
    // as its candidate reads them, and staff in the list and on its page.
    let read = async || {
        let mut read = Vec::new();
        for token in &tokens {
            let results = read_results(&published, token).await;
            let score = &results["results"][0]["outcomes"][0]["value"]["base"]["float"];
            read.push((score.clone(), placed(&results["rank"])));
        }
        let path = format!("/v1/examinations/{}/results", published.examination);
        let listed = published.instance.read(&path, &published.session).await;
        for entry in listed["data"].as_array().expect("the results") {
            let attempt = &entry["attempts"][0];
            let id = attempt["attempt"].as_str().expect("an identifier");
            let path = format!("/v1/attempts/{id}/result");
            let result = published.instance.read(&path, &published.session).await;
            for (outcomes, rank) in [(attempt, entry), (&result, &result)] {
                let score = &outcomes["outcomes"][0]["value"]["base"]["float"];
                read.push((score.clone(), placed(&rank["rank"])));
            }
        }
        read.sort_unstable_by_key(|(score, _)| score.to_string());
        read
    };
    let everywhere = |ranks: [(f64, Value); 2]| {
        ranks
            .into_iter()
            .flat_map(|(score, placed)| vec![(json!(score), placed); 3])
            .collect::<Vec<_>>()
    };
    assert_eq!(
        read().await,
        everywhere([(2.0, json!([2, false])), (3.0, json!([1, true]))])
    );

    let correction = json!({ "outcome": "SCORE", "value": 4, "reason": "Appeal 2027-014 upheld" });
    let corrected = published
        .instance
        .correct(&responses[1], &published.session, &correction)
        .await;

    assert_eq!(corrected.status(), StatusCode::CREATED);
    assert_eq!(
        read().await,
        everywhere([(3.0, json!([1, true])), (4.0, json!([null, null]))])
    );
    within(Duration::from_secs(30), async || {
        published.compute_ranks().await;
        let ranked = everywhere([(3.0, json!([2, false])), (4.0, json!([1, true]))]);
        read().await == ranked
    })
    .await;
}

/// The rank of `rank`, that of an entry, and whether it is within the cut.
fn placed(rank: &Value) -> Value {
    json!([rank["rank"], rank["cut"]["within"]])
}

/// A closed examination of two essays, both ended and neither marked, whose
/// rank has a cut of 1 place, with the entry token of each.
async fn closed_with_two_essays() -> (Published, Vec<String>) {
    let mut members = open_window();
    members["candidates_read"] = json!("score");
    members["rank"] = json!({
        "outcomes": ["SCORE"],
        "shown_to_candidates": true,
        "cut": { "places": 1, "multiple": 1, "label": "1 × kebutuhan" },
    });
    let published = Published::by_administrator((&essay_package(), 2), &members).await;
    let mut tokens = Vec::new();
    for (entry, _) in &published.codes {
        let entry_token = published.started(*entry).await;
        write_essay_and_end(&published, &entry_token).await;
        tokens.push(entry_token);
    }
    within(Duration::from_secs(30), || async {
        published.responses().await == 2
    })
    .await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    (published, tokens)
}

/// Marks the next essay of `published` with `value` as `marker`, the `nth` that
/// is marked. Returns its response.
async fn mark_next(published: &Published, marker: &str, (nth, value): (i64, u32)) -> String {
    let taken: Value = published.take(marker).await.json();
    let response = taken["id"].as_str().expect("an identifier").to_owned();
    let recorded = published
        .mark(marker, &response, &json!({ "SCORE": value }))
        .await;
    assert_eq!(recorded.status(), StatusCode::CREATED);
    published.final_results(nth).await;
    response
}

/// Releases every final result of `published`, and computes the ranks. Returns
/// the position of the first entry released.
async fn release_and_rank(published: &Published) -> usize {
    let released = published.release(&published.session, None).await;
    assert_eq!(released.status(), StatusCode::OK, "{}", released.text());
    published.compute_ranks().await;
    let entry = &released.json::<Value>()["released"][0];
    let of = |(code, _): &(EntryId, String)| *entry == code.to_string();
    published.codes.iter().position(of).expect("the entry")
}

/// The essay of one candidate is marked and released before that of the other
/// is marked better.
///
/// platform/ranks#Essay marked after a release
/// platform/results#Export before the last mark
/// platform/results-release#Release before the last mark
#[tokio::test]
async fn a_rank_is_final_and_says_who_is_within_the_cut_once_every_essay_is_marked() {
    let (published, tokens) = closed_with_two_essays().await;
    let marker = published
        .staff_session("budi@example.org", &[Role::Marker])
        .await;
    let path = format!("/v1/examinations/{}", published.examination);
    let staff_read = async |of| {
        let path = format!("{path}/{of}");
        published.instance.read(&path, &published.session).await
    };

    let mut first = None;
    let mut readings = Vec::new();
    for (nth, value) in [(1, 3), (2, 4)] {
        mark_next(&published, &marker, (nth, value)).await;
        let counts = staff_read("release").await;
        assert_eq!(counts["to_rank"], 2 - nth, "{counts}");
        let released = release_and_rank(&published).await;
        let position = *first.get_or_insert(released);
        let read = read_results(&published, &tokens[position]).await;
        let listed = staff_read("results").await;
        let entry = of_entry(&published, &listed, position);
        assert_eq!(entry["rank"], read["rank"]);
        let exported = published
            .instance
            .get(&format!("{path}/results/export"), &published.session)
            .await;
        let mut rows = exported.columns(["rank", "rank_final", "within_cut"]);
        rows.sort_unstable();
        let expected = if nth == 1 {
            [["", "", ""], ["1", "false", ""]]
        } else {
            [["1", "true", "true"], ["2", "true", "false"]]
        };
        assert_eq!(rows, expected);
        readings.push(read);
    }

    let [so_far, last] = &readings[..] else {
        panic!("two readings");
    };
    let attempt = &so_far["results"][0]["attempt"];
    let so_far_rank =
        json!({ "rank": 1, "ranked": 1, "final": false, "to_rank": 1, "attempt": attempt });
    assert_eq!(
        (&so_far["rank"], so_far.get("cut_label")),
        (&so_far_rank, None)
    );
    let last_rank = json!({
        "rank": 2, "ranked": 2, "final": true, "to_rank": 0, "attempt": attempt,
        "cut": { "within": false, "entries_within": 1, "eligible": true },
    });
    assert_eq!(
        (&last["rank"], &last["cut_label"]),
        (&last_rank, &json!("1 × kebutuhan"))
    );
}

/// The better of two essays, marked and released, is corrected to a worse
/// score, and then to one that moves nobody.
///
/// platform/ranks#Mark corrected after the release
#[tokio::test]
async fn a_final_rank_that_a_correction_changes_says_when() {
    let (published, tokens) = closed_with_two_essays().await;
    let marker = published
        .staff_session("budi@example.org", &[Role::Marker])
        .await;
    mark_next(&published, &marker, (1, 3)).await;
    let better = mark_next(&published, &marker, (2, 4)).await;
    release_and_rank(&published).await;

    // Each entry's rank, and when it changed.
    let ranked = async || {
        published.compute_ranks().await;
        let mut ranked = Vec::new();
        for token in &tokens {
            let rank = read_results(&published, token).await["rank"].clone();
            assert_eq!(rank["final"], true, "{rank}");
            ranked.push((rank["rank"].clone(), rank.get("changed_at").cloned()));
        }
        ranked
    };
    let correct = async |value: u32| {
        let correction = json!({ "outcome": "SCORE", "value": value, "reason": "Misread" });
        let corrected = published
            .instance
            .correct(&better, &published.session, &correction)
            .await;
        assert_eq!(corrected.status(), StatusCode::CREATED);
        published.final_results(2).await;
    };

    let before = ranked().await;
    assert!(before.iter().all(|(_, at)| at.is_none()), "{before:?}");
    correct(2).await;
    let changed = ranked().await;
    for ((was, _), (is, at)) in before.iter().zip(&changed) {
        assert!(was != is && at.is_some(), "{before:?} {changed:?}");
    }
    correct(1).await;
    assert_eq!(ranked().await, changed);
}

/// The better of two essays, marked and released, is that of the candidate who
/// is erased.
///
/// platform/ranks#Candidate erased after the release
#[tokio::test]
async fn an_erasure_leaves_the_other_candidate_outside_the_cut_as_they_read_it() {
    let (published, tokens) = closed_with_two_essays().await;
    let marker = published
        .staff_session("budi@example.org", &[Role::Marker])
        .await;
    for (nth, value) in [(1, 3), (2, 4)] {
        mark_next(&published, &marker, (nth, value)).await;
    }
    release_and_rank(&published).await;
    let first = read_results(&published, &tokens[0]).await;
    let better = usize::from(first["rank"]["rank"] != 1);
    let before = read_results(&published, &tokens[1 - better]).await;
    assert_eq!(before["rank"]["rank"], 2, "{before}");
    let path = format!("/v1/examinations/{}", published.examination);
    let entry = format!("{path}/entries/{}", published.codes[better].0);
    let entry = published.instance.read(&entry, &published.session).await;
    let record = entry["candidate_record"].as_str().expect("a record");

    let record = format!("/v1/candidate-records/{record}");
    let erased = published.instance.delete(&record, &published.session).await;

    assert_eq!(erased.status(), StatusCode::ACCEPTED, "{}", erased.text());
    published.compute_ranks().await;
    let after = read_results(&published, &tokens[1 - better]).await;
    assert_eq!(after, before);
    let exported = published
        .instance
        .get(&format!("{path}/results/export"), &published.session)
        .await;
    assert_eq!(
        exported.columns(["rank", "rank_final", "within_cut"]),
        [["2", "true", "false"]]
    );
}

/// The answer key of the first question is corrected to what the second
/// candidate chose, 15 seconds and less after the ranks were computed.
///
/// platform/rescoring#Results read as a rescoring ends
/// platform/rescoring#Scores and ranks before and after
/// platform/candidates#Candidate whose rank a rescoring changed
#[tokio::test]
async fn the_ranks_are_those_of_the_new_scores_as_soon_as_a_rescoring_has_ended() {
    let mut members = open_window();
    members["rank"] = json!({ "outcomes": ["SCORE"], "shown_to_candidates": false });
    let files = content::files();
    let published = Published::by_administrator((&files, 3), &members).await;
    for (position, choice) in [Some("ChoiceB"), Some("ChoiceA"), None].iter().enumerate() {
        let entry_token = published.enter(published.codes[position].0).await;
        let admitted = published.admit(published.codes[position].0).await;
        assert_eq!(admitted.status(), StatusCode::OK);
        let (session, attempt) = taken_attempt(&published, &entry_token).await;
        if let Some(choice) = choice {
            answer(&session, &attempt, "I1", choice).await;
        }
        end(&session, &attempt).await;
    }
    published.final_results(3).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let path = format!("/v1/examinations/{}/results", published.examination);
    let read = async || {
        let listed = published.instance.read(&path, &published.session).await;
        [0, 1, 2].map(|position| {
            let entry = of_entry(&published, &listed, position);
            let score = &entry["attempts"][0]["outcomes"][0]["value"]["base"]["float"];
            json!([score, entry["rank"]["rank"]])
        })
    };
    let ranked = [json!([1.0, 1]), json!([0.0, 2]), json!([0.0, 2])];
    assert_eq!(read().await, ranked);

    let examination = format!("/v1/examinations/{}", published.examination);
    let never = published
        .instance
        .read(&examination, &published.session)
        .await;
    assert!(never.get("last_rescoring").is_none(), "{never}");

    let corrected = with_another_key(files);
    rescore_with(&published, &published.session, &corrected, "red-planet").await;

    let ranked = [json!([0.0, 2]), json!([1.0, 1]), json!([0.0, 2])];
    assert_eq!(read().await, ranked);
    let rescored = published
        .instance
        .read(&examination, &published.session)
        .await;
    let last = &rescored["last_rescoring"];
    assert_eq!(
        json!([last["scores_changed"], last["ranks_changed"]]),
        json!([2, 2])
    );
    let with = &last["rescored_with"][0];
    assert_eq!(
        json!([with["kind"], with["title"], with["version"]]),
        json!(["item", "Red planet", 2])
    );
    let asker = published.instance.read("/v1/me", &published.session).await;
    assert_eq!(with["asked_by"], asker["id"]);
    let changes = published
        .instance
        .read(
            &format!("{examination}/rescoring/changes"),
            &published.session,
        )
        .await;
    let entries = published.entries().await;
    let change = |position: usize, scores: [f64; 2], ranks: [u32; 2]| {
        let entry = &entries[position];
        json!([
            entry["id"],
            entry["name"],
            entry["reference"],
            [{
                "identifier": "SCORE",
                "before": { "base": { "float": scores[0] } },
                "after": { "base": { "float": scores[1] } },
            }],
            { "before": ranks[0], "after": ranks[1] },
        ])
    };
    let read: Vec<Value> = changes["data"]
        .as_array()
        .expect("the changes")
        .iter()
        .map(|row| {
            json!([
                row["entry"],
                row["name"],
                row["reference"],
                row["scores"],
                row["rank"]
            ])
        })
        .collect();
    assert_eq!(
        read,
        [change(1, [0.0, 1.0], [2, 1]), change(0, [1.0, 0.0], [1, 2])]
    );
    let released = published.release(&published.session, None).await;
    assert_eq!(released.status(), StatusCode::OK, "{}", released.text());
    let held = held_of(&published, &entries).await;
    assert_eq!(held, [json!([2, 1]), json!([1, 2]), json!([2, null])]);
}

/// The planets package `files` with the choice A as the right one of its first
/// question.
fn with_another_key(files: Vec<(String, Vec<u8>)>) -> Vec<(String, Vec<u8>)> {
    files
        .into_iter()
        .map(|(path, bytes)| {
            if path != "items/item-1.xml" {
                return (path, bytes);
            }
            let item = String::from_utf8(bytes).expect("the item is UTF-8");
            let key = "ChoiceB</qti-value>";
            assert!(item.contains(key), "the item holds {key}");
            (path, item.replace(key, "ChoiceA</qti-value>").into_bytes())
        })
        .collect()
}

/// The rank of each of `entries`, and the one before the last rescoring, in
/// the copy of what is held of its candidate.
async fn held_of(published: &Published, entries: &[Value]) -> Vec<Value> {
    let mut held = Vec::new();
    for entry in entries {
        let record = entry["candidate_record"].as_str().expect("a record");
        let copy = exported(published, &published.session, record).await;
        let entered = &document(&copy)["examinations"][0];
        held.push(json!([
            entered["rank"]["rank"],
            entered["rank_before_rescoring"]
        ]));
    }
    held
}

/// The first candidate is terminated, the second ends their attempt, and the
/// close ends the attempt of the third.
///
/// platform/ranks#Terminated attempt read by staff
/// platform/ranks#Terminated attempt read by its candidate
/// platform/ranks#Attempts ended by a close or a move
/// platform/results#Export of a terminated attempt
/// platform/score-board#Attempt terminated for misconduct
#[tokio::test]
async fn a_terminated_attempt_has_no_rank_and_no_row_of_the_board_and_one_a_close_ended_has_both() {
    let mut members = with_board();
    members["rank"] = json!({ "outcomes": ["SCORE"], "shown_to_candidates": true });
    let files = content::files();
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
        let listed = published.instance.read(&path, administrator).await;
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
        assert_eq!(results["rank_to_come"], false, "{results}");
        told.push(["rank", "closes_at"].map(|member| results.get(member).is_some()));
    }
    assert_eq!(told, [[false, false], [true, true]]);

    assert_eq!(published.close().await.status(), StatusCode::OK);
    published.completed(3).await;
    within(Duration::from_secs(30), || async {
        published.compute_ranks().await;
        let listed = published.instance.read(&path, administrator).await;
        of_entry(&published, &listed, 2)["rank"]["ranked"] == 2
    })
    .await;
    let listed = published.instance.read(&path, administrator).await;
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
        .get(&format!("{path}/export"), administrator)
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
/// platform/ranks#Termination the kernel refused
#[tokio::test]
async fn an_entry_whose_termination_the_kernel_refused_is_ranked() {
    let proxy = RecordingProxy::start().await;
    let files = content::files();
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
